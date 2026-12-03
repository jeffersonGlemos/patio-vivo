//! The simulation's own clockwork: the autopilot that keeps orders and deliveries coming.

use laravel::db;
use laravel::model::update;

use crate::actions::{activity, orders, receipts};
use crate::models::Simulation;
use crate::support::lang::Text;
use crate::workflows::{FulfillOrder, ReceiveGoods};

const WAREHOUSES: [&str; 3] = ["WH-A", "WH-B", "WH-C"];
/// The autopilot waits while this many orders are still on the floor.
const MAX_OPEN_ORDERS: i64 = 6;
/// Every this many runs a supplier's delivery comes in instead, while few are still open.
const DELIVERY_EVERY: i64 = 3;
const MAX_OPEN_RECEIPTS: i64 = 2;

/// Runs every few seconds in the server process: when the autopilot is on and its interval has
/// passed, generates an order for the next warehouse in turn and starts its fulfilment; every
/// few runs, a delivery to receive instead.
pub async fn autopilot() -> laravel::Result<()> {
    let mut simulation = Simulation::current().await?;
    let now = laravel::now();
    let due = simulation.autopilot_ran_at.is_none_or(|ran| {
        now.timestamp().as_millisecond() - ran.as_millisecond() >= i64::from(simulation.autopilot_every_s) * 1000
    });
    if !simulation.autopilot || !due {
        return Ok(());
    }

    update!(simulation {
        autopilot_ran_at: Some(now.timestamp())
    })
    .await?;
    let (open, total): (i64, i64) =
        db::query!("SELECT count(*) FILTER (WHERE status NOT IN ('shipped', 'cancelled')), count(*) FROM orders")
            .select_one_as()
            .await?
            .unwrap_or_default();
    let (open_receipts, receipts_total): (i64, i64) =
        db::query!("SELECT count(*) FILTER (WHERE status NOT IN ('stored', 'cancelled')), count(*) FROM receipts")
            .select_one_as()
            .await?
            .unwrap_or_default();
    if (total + receipts_total) % DELIVERY_EVERY == DELIVERY_EVERY - 1 && open_receipts < MAX_OPEN_RECEIPTS {
        return deliver(WAREHOUSES[receipts_total as usize % WAREHOUSES.len()]).await;
    }
    if open >= MAX_OPEN_ORDERS {
        return Ok(());
    }

    let warehouse = WAREHOUSES[total as usize % WAREHOUSES.len()];
    let id = orders::random(warehouse).await?;
    FulfillOrder { order_id: id }
        .start()
        .unique(format!("orders.{id}"))
        .await?;
    let code = db::query!("SELECT code FROM orders WHERE id = {id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    activity::record(
        "simulation",
        Text::key("activity.autopilot_order")
            .with("order", code.clone())
            .with("warehouse", Text::key(format!("warehouse.name.{warehouse}"))),
        Some(&code),
    )
    .await?;

    Ok(())
}

async fn deliver(warehouse: &str) -> laravel::Result<()> {
    let id = receipts::random(warehouse).await?;
    ReceiveGoods { receipt_id: id }
        .start()
        .unique(format!("receipts.{id}"))
        .await?;
    let code = db::query!("SELECT code FROM receipts WHERE id = {id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    activity::record(
        "simulation",
        Text::key("activity.autopilot_receipt")
            .with("receipt", code.clone())
            .with("warehouse", Text::key(format!("warehouse.name.{warehouse}"))),
        Some(&code),
    )
    .await?;

    Ok(())
}

/// Logs a change to the settings in words every screen can read.
pub async fn changed(simulation: &Simulation) -> laravel::Result<()> {
    let switch = |on: bool| Text::key(if on { "common.on" } else { "common.off" });
    activity::record(
        "simulation",
        Text::key("activity.simulation_changed")
            .with("autopilot", switch(simulation.autopilot))
            .with("every", simulation.autopilot_every_s)
            .with("pace", Text::from(format!("{}", simulation.pace)))
            .with("release", switch(simulation.manual_release)),
        None,
    )
    .await?;

    Ok(())
}
