mod fulfill_order;
mod receive_goods;

pub use fulfill_order::FulfillOrder;
pub use receive_goods::ReceiveGoods;

use laravel::workflow::Run;

use crate::actions::missions;

/// Sleeps until `mission` is over. Each look at its end is a recorded step, so replays take the
/// same turns.
pub(crate) async fn wait_until_done(run: &Run, name: &str, mission: &str) -> laravel::Result<()> {
    for round in 1.. {
        let end = run
            .step(
                format!("{name}: término {round}"),
                missions::finishing_at(mission.to_string()),
            )
            .await?;
        let Some(at) = end else { break };
        run.sleep_until(at).named(format!("{name} {round}")).await?;
    }

    Ok(())
}
