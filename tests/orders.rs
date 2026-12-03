use app::actions::orders;
use app::models::{Order, OrderStatus};
use app::seeders;
use app::support::packing::{self, Item};
use app::workflows::FulfillOrder;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn reserved_units() -> laravel::Result<i64> {
    Ok(db::query!("SELECT COALESCE(SUM(reserved), 0)::bigint FROM stock")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

async fn units() -> laravel::Result<i64> {
    Ok(db::query!("SELECT COALESCE(SUM(quantity), 0)::bigint FROM stock")
        .scalar::<i64>()
        .await?
        .unwrap_or(0))
}

#[laravel::test]
async fn an_order_is_picked_packed_loaded_at_a_bay_and_shipped(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let before = units().await?;
    let id = orders::random("WH-A").await?;
    let ordered = db::query!("SELECT SUM(quantity)::bigint FROM order_lines WHERE order_id = {id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    let run = app.workflow(FulfillOrder { order_id: id }).await;

    run.assert_sleeping();
    let order = Order::find_or_fail(id as u64).await?;
    assert_eq!(order.status, OrderStatus::Picking);
    assert!(order.picker_id.is_some());
    assert_eq!(reserved_units().await?, ordered);

    app.travel(1.hours());
    run.advance().await;

    run.assert_sleeping();
    let order = Order::find_or_fail(id as u64).await?;
    assert_eq!(order.status, OrderStatus::Loading);
    assert!(order.pallets >= 1);
    assert!(order.truck_id.is_some() && order.dock_id.is_some() && order.forklift_id.is_some());
    assert_eq!(units().await?, before - ordered);
    assert_eq!(reserved_units().await?, 0);
    app.assert_database_has("dock_appointments", json!({ "order_id": id }))
        .await;
    app.assert_database_has(
        "stock_movements",
        json!({ "reason": "picking", "reference": order.code }),
    )
    .await;

    app.travel(3.hours());
    run.advance().await;

    run.assert_completed();
    let order = Order::find_or_fail(id as u64).await?;
    assert_eq!(order.status, OrderStatus::Shipped);
    app.assert_database_has("shipments", json!({ "order_id": id })).await;

    Ok(())
}

#[laravel::test]
async fn an_order_with_no_stock_to_reserve_is_cancelled(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    db::query!("UPDATE stock SET reserved = quantity").update().await?;
    let id = orders::create("WH-A", "Cliente", "Campinas", &[("BEB-1001".into(), 3)]).await?;

    let run = app.workflow(FulfillOrder { order_id: id }).await;

    run.assert_completed();
    assert_eq!(Order::find_or_fail(id as u64).await?.status, OrderStatus::Cancelled);

    Ok(())
}

#[test]
fn units_share_boxes_and_shrink_to_the_smallest_size_that_fits() {
    let packages = packing::pack(&[Item {
        volume_m3: 0.004,
        weight_kg: 1.0,
        quantity: 2,
    }]);

    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].kind, "box.small");
    assert_eq!(packing::pallets(&packages), 1);
}

#[laravel::test]
async fn generating_an_order_starts_its_fulfilment(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let workflows = laravel::workflow::fake();

    app.post("/waretrack/orders")
        .json(json!({ "warehouse": "WH-B" }))
        .await
        .assert_ok();

    workflows.assert_started_times::<FulfillOrder>(1);
    app.assert_database_has("orders", json!({ "status": "received" })).await;

    Ok(())
}

#[laravel::test]
async fn an_unknown_warehouse_is_rejected(app: Application) {
    app.post("/waretrack/orders")
        .json(json!({ "warehouse": "WH-Z" }))
        .await
        .assert_unprocessable();
}
