use app::actions::receipts;
use app::repositories::receipts as receipts_board;
use app::seeders;
use app::workflows::ReceiveGoods;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn units_of(sku: &str) -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT COALESCE(SUM(s.quantity), 0)::bigint FROM stock s JOIN products p ON p.id = s.product_id
         WHERE p.sku = {sku}"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

async fn status(id: i64) -> laravel::Result<String> {
    Ok(db::query!("SELECT status::text FROM receipts WHERE id = {id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default())
}

/// Slots that ended up over their usable volume or weight, or holding more than one product.
async fn overfilled_slots() -> laravel::Result<i64> {
    Ok(db::query!(
        "SELECT count(*) FROM (
             SELECT l.id FROM locations l JOIN stock s ON s.location_id = l.id JOIN products p ON p.id = s.product_id
             WHERE l.id IN (SELECT location_id FROM receipt_pallets)
             GROUP BY l.id, l.width_cm, l.height_cm, l.depth_cm, l.max_weight_kg
             HAVING SUM(s.quantity * p.width_cm * p.height_cm * p.depth_cm / 1e6)
                        > l.width_cm * l.height_cm * l.depth_cm / 1e6 * 0.9 + 1e-9
                 OR SUM(s.quantity * p.weight_kg) > l.max_weight_kg + 1e-9
                 OR count(DISTINCT s.product_id) > 1
         ) over"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0))
}

/// Each wake plans the next stretch from that moment on, so the clock moves once per stage:
/// unloading, the count, and every pallet's trip.
async fn finish(app: &Application, run: &laravel::testing::TestRun) {
    for _ in 0..12 {
        app.travel(1.hours());
        run.advance().await;
    }
}

#[laravel::test]
async fn a_delivery_is_unloaded_counted_and_put_away_slot_by_slot(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let before = units_of("HIG-5004").await?;
    let id = receipts::create("WH-B", "Fornecedor", &[("HIG-5004".into(), 10)]).await?;

    let run = app.workflow(ReceiveGoods { receipt_id: id }).await;

    run.assert_sleeping();
    assert_eq!(status(id).await?, "unloading");
    let pallets = db::query!("SELECT count(*) FROM receipt_pallets WHERE receipt_id = {id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(pallets, 1);
    // A load that fits where the product already is goes there whole.
    let first_slot_held_it = db::query!(
        "SELECT EXISTS (SELECT 1 FROM stock s JOIN products p ON p.id = s.product_id
                        WHERE p.sku = 'HIG-5004'
                          AND s.location_id = (SELECT location_id FROM receipt_pallets
                                               WHERE receipt_id = {id} ORDER BY number LIMIT 1))"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false);
    assert!(first_slot_held_it);
    assert_eq!(units_of("HIG-5004").await?, before);
    // The screens see it on its way, with its pallet still on the truck.
    let card = receipts_board::board()
        .await?
        .into_iter()
        .find(|card| card.status == "unloading")
        .expect("the receipt is on the board");
    assert!(card.pallets.iter().all(|pallet| !pallet.taken && !pallet.stored));

    finish(&app, &run).await;

    run.assert_completed();
    assert_eq!(status(id).await?, "stored");
    let counted = db::query!("SELECT counted::bigint FROM receipt_lines WHERE receipt_id = {id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(units_of("HIG-5004").await?, before + counted);
    let moved = db::query!(
        "SELECT COALESCE(SUM(quantity), 0)::bigint FROM stock_movements
         WHERE reason = 'putaway' AND reference = (SELECT code FROM receipts WHERE id = {id})"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(moved, counted);
    assert_eq!(overfilled_slots().await?, 0);
    app.assert_database_has("dock_appointments", json!({ "operation": "unloading" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_large_load_fills_whole_slots_instead_of_topping_up_many(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let id = receipts::create("WH-B", "Fornecedor", &[("HIG-5004".into(), 120)]).await?;

    receipts::plan_putaway(id).await?;

    // A slot takes 42 of these cartons, so three pallets carry them, with a spare for a slot
    // that already holds some.
    let (pallets, planned, smallest): (i64, i64, i32) = db::query!(
        "SELECT count(*), SUM(quantity)::bigint, MIN(quantity) FROM receipt_pallets WHERE receipt_id = {id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    assert_eq!(planned, 120);
    assert!(pallets <= 4, "{pallets} pallets");
    assert!(smallest >= 10, "a pallet of {smallest}");

    Ok(())
}

#[laravel::test]
async fn chilled_goods_land_in_the_cold_room_through_warehouse_b(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let id = receipts::create("WH-C", "Laticínios", &[("FRI-9102".into(), 40)]).await?;

    let run = app.workflow(ReceiveGoods { receipt_id: id }).await;
    finish(&app, &run).await;

    run.assert_completed();
    let (dock_warehouse, outside_cold_room): (String, i64) = db::query!(
        "SELECT w.code,
                (SELECT count(*) FROM receipt_pallets rp JOIN locations l ON l.id = rp.location_id
                 JOIN warehouses lw ON lw.id = l.warehouse_id WHERE rp.receipt_id = r.id AND lw.code <> 'WH-C')
         FROM receipts r JOIN docks d ON d.id = r.dock_id JOIN warehouses w ON w.id = d.warehouse_id
         WHERE r.id = {id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    assert_eq!(dock_warehouse, "WH-B");
    assert_eq!(outside_cold_room, 0);

    Ok(())
}

#[laravel::test]
async fn a_delivery_with_no_room_anywhere_is_cancelled(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    db::query!("UPDATE locations SET max_weight_kg = 0").update().await?;
    let id = receipts::create("WH-A", "Fornecedor", &[("HIG-5004".into(), 10)]).await?;

    let run = app.workflow(ReceiveGoods { receipt_id: id }).await;

    run.assert_completed();
    assert_eq!(status(id).await?, "cancelled");
    app.assert_database_missing("receipt_pallets", json!({ "receipt_id": id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_short_count_is_noted_and_only_what_arrived_is_stored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    // Every third delivery comes up short.
    let mut id = 0;
    while id % 3 != 0 || id == 0 {
        id = receipts::create("WH-B", "Fornecedor", &[("HIG-5004".into(), 60)]).await?;
    }
    receipts::plan_putaway(id).await?;

    let missing = receipts::check(id).await?;

    assert!(missing >= 1);
    let (planned, counted, on_pallets): (i64, i64, i64) = db::query!(
        "SELECT rl.planned::bigint, rl.counted::bigint,
                (SELECT SUM(quantity)::bigint FROM receipt_pallets WHERE receipt_line_id = rl.id)
         FROM receipt_lines rl WHERE rl.receipt_id = {id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    assert_eq!(counted, planned - i64::from(missing));
    assert_eq!(on_pallets, counted);
    let noted = db::query!("SELECT note->>'key' FROM receipts WHERE id = {id}")
        .scalar::<String>()
        .await?;
    assert_eq!(noted.as_deref(), Some("receipt.note.short"));

    Ok(())
}

#[laravel::test]
async fn announcing_a_delivery_starts_receiving_it(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let workflows = laravel::workflow::fake();

    app.post("/waretrack/receipts")
        .json(json!({ "warehouse": "WH-A" }))
        .await
        .assert_ok();

    workflows.assert_started_times::<ReceiveGoods>(1);
    app.assert_database_has("receipts", json!({ "status": "scheduled" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_delivery_for_an_unknown_warehouse_is_rejected(app: Application) {
    app.post("/waretrack/receipts")
        .json(json!({ "warehouse": "WH-Z" }))
        .await
        .assert_unprocessable();
}

#[test]
fn a_line_goes_where_it_fits_whole_or_else_to_the_roomiest_slot() {
    // The best-ranked slot that takes everything left wins, even over a roomier one.
    assert_eq!(receipts::next_pallet(&[3, 40, 30], 25, 5), Some((1, 25)));
    // Nothing takes it all: the roomiest slot gets a full pallet.
    assert_eq!(receipts::next_pallet(&[3, 12, 20], 50, 5), Some((2, 20)));
    // Slivers of room are passed over...
    assert_eq!(receipts::next_pallet(&[2, 3], 50, 5), None);
    // ...unless they finish the line.
    assert_eq!(receipts::next_pallet(&[2, 3], 2, 5), Some((0, 2)));
}
