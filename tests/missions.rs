use app::actions::missions::{self, Leg};
use app::repositories::missions as plans;
use app::repositories::routing;
use app::seeders;
use app::support::motion::Phase;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn a_forklift_drives_the_network_from_where_it_is_to_its_stops(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;

    let code = missions::dispatch(
        "FL-01",
        None,
        &[Leg::to("D-02-STG").wait(30.0, "Pré-embarque")],
        "test",
        "Teste",
    )
    .await?;

    let mission = plans::actor("FL-01")
        .await?
        .and_then(|plan| plan.mission)
        .expect("a mission");
    let charger = routing::node("CHG").await?.expect("the charger");
    let staging = routing::node("D-02-STG").await?.expect("the staging node");
    assert_eq!(mission.code, code);
    assert_eq!(mission.route.path.first(), Some(&[charger.x, charger.y]));
    assert_eq!(mission.route.path.last(), Some(&[staging.x, staging.y]));
    assert_eq!(mission.route.stops.len(), 1);
    assert!(mission.route.length() > 20.0);

    Ok(())
}

#[laravel::test]
async fn the_state_is_derived_from_the_plan_and_the_clock(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    missions::dispatch(
        "FL-01",
        None,
        &[Leg::to("D-02-STG").wait(30.0, "Pré-embarque")],
        "test",
        "Teste",
    )
    .await?;
    let mission = plans::actor("FL-01")
        .await?
        .and_then(|plan| plan.mission)
        .expect("a mission");

    let at = |seconds: f64| {
        Timestamp::from_millisecond(mission.started_at.as_millisecond() + (seconds * 1000.0) as i64).unwrap()
    };
    let drive = mission.route.length() / mission.speed_mps;

    assert_eq!(mission.motion_at(at(1.0)).phase, Phase::Moving);
    assert_eq!(mission.motion_at(at(drive + 10.0)).phase, Phase::Dwelling);
    assert_eq!(mission.motion_at(at(drive + 31.0)).phase, Phase::Arrived);

    Ok(())
}

#[laravel::test]
async fn a_new_mission_takes_over_from_the_running_one(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let first = missions::dispatch("OP-01", None, &[Leg::to("A-A03-B04")], "test", "Primeira").await?;

    let second = missions::dispatch("OP-01", None, &[Leg::to("A-PACK")], "test", "Segunda").await?;

    let mission = plans::actor("OP-01")
        .await?
        .and_then(|plan| plan.mission)
        .expect("a mission");
    assert_eq!(mission.code, second);
    app.assert_database_has("missions", json!({ "code": first })).await;
    let cancelled = laravel::db::query!("SELECT cancelled_at IS NOT NULL FROM missions WHERE code = {first}")
        .scalar::<bool>()
        .await?;
    assert_eq!(cancelled, Some(true));

    Ok(())
}

#[laravel::test]
async fn trucks_cannot_be_routed_through_the_warehouse_floor(app: Application) {
    app.seed(seeders::warehouse).await;

    let result = missions::dispatch("TRK-101", Some("HW-W"), &[Leg::to("A-PACK")], "test", "Teste").await;

    assert!(result.is_err());
}
