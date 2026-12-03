use app::actions::dock_operations::{self, Operation};
use app::actions::{orders, simulation};
use app::models::{Order, OrderStatus, Simulation};
use app::repositories::missions as plans;
use app::seeders;
use app::workflows::{FulfillOrder, ReceiveGoods};
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

async fn paused_at(code: &str) -> laravel::Result<Option<Timestamp>> {
    Ok(plans::mission(code).await?.and_then(|mission| mission.paused_at))
}

async fn configure(change: impl FnOnce(&mut Simulation)) -> laravel::Result<()> {
    let mut settings = Simulation::current().await?;
    let mut wanted = Simulation::current().await?;
    change(&mut wanted);
    update!(settings {
        autopilot: wanted.autopilot,
        pace: wanted.pace,
        manual_release: wanted.manual_release,
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn pausing_a_truck_freezes_the_forklift_paired_with_it_until_both_resume(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let visit = dock_operations::dispatch("TRK-101", "D-02", Operation::Loading, 3, "cargo.beverages").await?;
    let path = format!("/waretrack/missions/{}/pause", visit.truck_mission);

    app.post(&path).await.assert_redirect();

    let frozen = paused_at(&visit.truck_mission).await?.expect("truck paused");
    assert_eq!(paused_at(&visit.forklift_mission).await?, Some(frozen));
    app.assert_database_has(
        "activities",
        json!({ "kind": "mission", "subject": visit.truck_mission }),
    )
    .await;

    app.travel(10.minutes());
    app.delete(&path).await.assert_redirect();

    let truck = plans::mission(&visit.truck_mission).await?.expect("truck");
    let forklift = plans::mission(&visit.forklift_mission).await?.expect("forklift");
    assert_eq!(truck.paused_at, None);
    assert_eq!(forklift.paused_at, None);
    // Ten minutes of travel, plus the moments the test itself took.
    assert!((600_000..605_000).contains(&truck.paused_ms));
    // The truck still backs in before the forklift reaches its door, ten minutes later than booked.
    let arrives = db::query!(
        "SELECT starts_at FROM dock_appointments WHERE truck_mission_id = (SELECT id FROM missions WHERE code = {visit.truck_mission})"
    )
    .scalar::<Timestamp>()
    .await?
    .expect("appointment");
    assert_eq!(
        arrives.as_millisecond(),
        visit.arrives_at.as_millisecond() + truck.paused_ms
    );

    Ok(())
}

#[laravel::test]
async fn a_paused_truck_takes_no_new_visits(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let visit = dock_operations::dispatch("TRK-101", "D-02", Operation::Loading, 2, "cargo.supplies").await?;
    app.post(format!("/waretrack/missions/{}/pause", visit.truck_mission))
        .await
        .assert_redirect();

    app.post("/waretrack/dock-visits")
        .json(json!({ "truck": "TRK-101", "dock": "D-04", "operation": "unloading", "pallets": 2, "cargo": "cargo.returns" }))
        .await
        .assert_invalid(&["truck"]);

    Ok(())
}

#[laravel::test]
async fn cancelling_a_dock_visit_stops_the_truck_and_drops_the_forklift_work(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let visit = dock_operations::dispatch("TRK-102", "D-04", Operation::Unloading, 2, "cargo.returns").await?;

    app.post(format!("/waretrack/missions/{}/cancellation", visit.truck_mission))
        .await
        .assert_redirect();

    let truck = plans::mission(&visit.truck_mission).await?.expect("truck");
    assert!(truck.cancelled_at.is_some());
    let forklift = plans::mission(&visit.forklift_mission).await?;
    assert!(forklift.is_none_or(|mission| mission.cancelled_at.is_some()));
    app.assert_database_missing("dock_appointments", json!({ "ends_at": visit.departs_at.to_string() }))
        .await;

    Ok(())
}

#[laravel::test]
async fn work_for_an_order_cannot_be_cancelled(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let id = orders::random("WH-A").await?;
    orders::reserve(id).await?;
    let picking = orders::send_picker(id).await?;

    app.post(format!("/waretrack/missions/{}/cancellation", picking.mission))
        .await
        .assert_invalid(&["mission"]);
    assert!(
        plans::mission(&picking.mission)
            .await?
            .is_some_and(|mission| mission.cancelled_at.is_none())
    );

    Ok(())
}

#[laravel::test]
async fn a_held_order_waits_for_its_release_before_a_dock_is_booked(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    configure(|settings| settings.manual_release = true).await?;
    let id = orders::random("WH-B").await?;

    let run = app.workflow(FulfillOrder { order_id: id }).await;
    app.travel(1.hours());
    run.advance().await;

    run.assert_waiting_for(orders::release_token(id));
    let order = Order::find_or_fail(id as u64).await?;
    assert_eq!(order.status, OrderStatus::Packed);
    assert!(order.awaiting_release);
    assert!(order.dock_id.is_none());

    run.resume(orders::release_token(id), orders::Released).await;

    let order = Order::find_or_fail(id as u64).await?;
    assert_eq!(order.status, OrderStatus::Loading);
    assert!(!order.awaiting_release);

    Ok(())
}

#[laravel::test]
async fn releasing_an_order_that_is_not_held_is_rejected(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let id = orders::random("WH-A").await?;
    let code = Order::find_or_fail(id as u64).await?.code;

    app.post(format!("/waretrack/orders/{code}/release"))
        .await
        .assert_invalid(&["order"]);

    Ok(())
}

#[laravel::test]
async fn the_pace_speeds_up_missions_planned_after_it_changes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let calm = dock_operations::dispatch("TRK-101", "D-02", Operation::Loading, 2, "cargo.supplies").await?;

    configure(|settings| settings.pace = 2.0).await?;
    let brisk = dock_operations::dispatch("TRK-102", "D-04", Operation::Loading, 2, "cargo.supplies").await?;

    let calm = plans::mission(&calm.truck_mission).await?.expect("calm");
    let brisk = plans::mission(&brisk.truck_mission).await?.expect("brisk");
    assert_eq!(brisk.speed_mps, calm.speed_mps * 2.0);

    Ok(())
}

#[laravel::test]
async fn the_settings_are_validated_saved_and_logged(app: Application) -> laravel::Result<()> {
    let settings = json!({ "autopilot": true, "autopilot_every_s": 30, "pace": 2.0, "manual_release": true });

    app.put("/waretrack/simulation").json(settings).await.assert_redirect();

    let saved = Simulation::current().await?;
    assert!(saved.autopilot && saved.manual_release);
    assert_eq!(saved.autopilot_every_s, 30);
    assert_eq!(saved.pace, 2.0);
    app.assert_database_has("activities", json!({ "kind": "simulation" }))
        .await;

    app.put("/waretrack/simulation")
        .json(json!({ "autopilot": true, "autopilot_every_s": 2, "pace": 9.0, "manual_release": false }))
        .await
        .assert_invalid(&["autopilot_every_s", "pace"]);

    Ok(())
}

#[laravel::test]
async fn a_notice_reaches_the_activity_log(app: Application) {
    app.post("/waretrack/notices")
        .json(json!({ "message": "Doca 03 em manutenção" }))
        .await
        .assert_redirect();

    app.assert_database_has("activities", json!({ "kind": "notice" })).await;
}

#[laravel::test]
async fn bays_and_dock_doors_are_off_limits_to_manual_missions(app: Application) {
    app.post("/waretrack/missions")
        .json(json!({ "actor": "FL-01", "to": "D-02-DOOR", "wait_s": 10 }))
        .await
        .assert_invalid(&["to"]);
}

#[laravel::test]
async fn the_autopilot_generates_an_order_when_it_is_due(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let workflows = laravel::workflow::fake();

    simulation::autopilot().await?;
    workflows.assert_started_times::<FulfillOrder>(0);

    configure(|settings| settings.autopilot = true).await?;
    simulation::autopilot().await?;
    simulation::autopilot().await?;

    workflows.assert_started_times::<FulfillOrder>(1);
    app.assert_database_count("orders", 1).await;

    Ok(())
}

#[laravel::test]
async fn every_third_autopilot_run_brings_a_delivery(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let workflows = laravel::workflow::fake();
    configure(|settings| settings.autopilot = true).await?;

    for _ in 0..3 {
        db::query!("UPDATE simulations SET autopilot_ran_at = NULL")
            .update()
            .await?;
        simulation::autopilot().await?;
    }

    workflows.assert_started_times::<FulfillOrder>(2);
    workflows.assert_started_times::<ReceiveGoods>(1);
    app.assert_database_count("receipts", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_control_room_shows_the_simulation_and_the_log(app: Application) {
    app.seed(seeders::warehouse).await;

    app.get("/waretrack/control")
        .await
        .assert_ok()
        .assert_inertia()
        .component("ControlRoom")
        .has("simulation")
        .has("activities")
        .has("missions")
        .has("products");
}

#[laravel::test]
async fn a_manual_mission_is_planned_for_the_actor_and_logged(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;

    app.post("/waretrack/missions")
        .json(json!({ "actor": "FL-01", "to": "Y-MID-N", "wait_s": 30 }))
        .await
        .assert_redirect();

    let manual = db::query!("SELECT count(*) FROM missions WHERE purpose = 'manual'")
        .scalar::<i64>()
        .await?;
    assert_eq!(manual, Some(1));
    app.assert_database_has("activities", json!({ "kind": "mission" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_paused_actor_takes_no_manual_mission(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let visit = dock_operations::dispatch("TRK-101", "D-01", Operation::Unloading, 2, "cargo.returns").await?;
    app.post(format!("/waretrack/missions/{}/pause", visit.truck_mission))
        .await
        .assert_redirect();

    app.post("/waretrack/missions")
        .json(json!({ "actor": "TRK-101", "to": "HW-W", "wait_s": 30 }))
        .await
        .assert_invalid(&["actor"]);

    Ok(())
}

#[laravel::test]
async fn only_a_running_mission_pauses_and_only_a_paused_one_resumes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let visit = dock_operations::dispatch("TRK-102", "D-04", Operation::Loading, 2, "cargo.supplies").await?;
    let path = format!("/waretrack/missions/{}/pause", visit.truck_mission);

    app.delete(&path).await.assert_invalid(&["mission"]);
    app.post("/waretrack/missions/MIS-99999/pause")
        .await
        .assert_invalid(&["mission"]);
    app.post(&path).await.assert_redirect();
    app.post(&path).await.assert_invalid(&["mission"]);

    Ok(())
}

#[laravel::test]
async fn the_forms_errors_are_phrases_the_page_translates(app: Application) {
    app.post("/waretrack/notices")
        .json(json!({ "message": "" }))
        .await
        .assert_invalid_messages(&[("message", "validation.notice_required")]);

    app.post("/waretrack/dock-visits")
        .json(json!({ "truck": "TRK-101", "dock": "D-01", "operation": "loading", "pallets": 50, "cargo": "cargo.returns" }))
        .await
        .assert_invalid_messages(&[("pallets", "validation.pallets")]);
}
