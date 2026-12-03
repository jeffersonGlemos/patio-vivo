use laravel::queue::Queueable;
use laravel::workflow::{Run, workflow};

use crate::actions::orders;
use crate::workflows::wait_until_done;

/// Takes an order from received to shipped. The sleeps follow the plan: the run wakes when the
/// picker's walk or the truck's time at the bay should be over, and sleeps again if a pause in
/// the control room moved that end.
#[derive(Queueable)]
pub struct FulfillOrder {
    pub order_id: i64,
}

#[workflow(name = "orders.fulfill")]
impl FulfillOrder {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        let id = self.order_id;

        let tasks = run.step("reservar estoque", orders::reserve(id)).await?;
        if tasks == 0 {
            run.set_attribute("phase", "cancelled");
            return Ok(());
        }

        run.set_attribute("phase", "picking");
        let picking = run.step("enviar separador", orders::send_picker(id)).await?;
        wait_until_done(run, "separação", &picking.mission).await?;
        run.step("confirmar coleta", orders::confirm_picks(id)).await?;
        run.step("embalar", orders::pack(id)).await?;

        if run.step("reter para liberação", orders::hold(id)).await? {
            run.set_attribute("phase", "awaiting_release");
            run.wait_for(orders::release_token(id)).await?;
            run.step("liberar", orders::released(id)).await?;
        }

        run.set_attribute("phase", "loading");
        let visit = run.step("reservar doca", orders::book_dock(id)).await?;
        wait_until_done(run, "carregamento", &visit.truck_mission).await?;
        run.step("expedir", orders::ship(id)).await?;

        run.set_attribute("phase", "shipped");
        Ok(())
    }
}
