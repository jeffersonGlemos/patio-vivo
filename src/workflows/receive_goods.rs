use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

use crate::actions::receipts;
use crate::workflows::wait_until_done;

/// Takes a receipt from announced to stored. Every pallet gets its slot before the truck leaves
/// for the dock; the run then follows the plan, sleeping until the unloading, the count and each
/// pallet's landing are due, and posting the pallet's stock the moment it is in its slot.
#[derive(Queueable)]
pub struct ReceiveGoods {
    pub receipt_id: i64,
}

#[workflow(name = "receipts.receive")]
impl ReceiveGoods {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        let id = self.receipt_id;

        let pallets = run.step("sugerir endereços", receipts::plan_putaway(id)).await?;
        if pallets == 0 {
            run.set_attribute("phase", "cancelled");
            return Ok(());
        }

        run.set_attribute("phase", "unloading");
        let visit = run.step("reservar doca", receipts::book_dock(id)).await?;
        wait_until_done(run, "descarga", &visit.forklift_mission).await?;

        run.set_attribute("phase", "checking");
        let checking = run.step("enviar conferente", receipts::send_checker(id)).await?;
        wait_until_done(run, "conferência", &checking.mission).await?;
        run.step("conferir", receipts::check(id)).await?;

        run.set_attribute("phase", "putaway");
        let putaway = run.step("enviar empilhadeira", receipts::send_forklift(id)).await?;
        for (index, pallet) in putaway.pallets.iter().enumerate() {
            let number = index + 1;
            for round in 1.. {
                let at = run
                    .step(format!("palete {number}: pouso {round}"), receipts::landing_at(*pallet))
                    .await?;
                let Some(at) = at else { break };
                run.sleep_until(at).named(format!("palete {number} {round}")).await?;
            }
            run.step(format!("guardar palete {number}"), receipts::post_pallet(*pallet))
                .await?;
        }
        wait_until_done(run, "guarda", &putaway.mission).await?;
        run.step("concluir", receipts::complete(id)).await?;

        run.set_attribute("phase", "stored");
        Ok(())
    }
}
