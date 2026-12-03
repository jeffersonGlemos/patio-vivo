use app::actions::dock_operations::{self, Operation};
use app::seeders;
use app::services::fleet::Fleet;
use app::services::telemetry::SystemLoad;
use laravel::testing::prelude::*;

fn truck_mission(fleet: &Fleet) -> Option<app::repositories::missions::MissionPlan> {
    fleet
        .plans()
        .actors
        .iter()
        .find(|plan| plan.actor.code == "TRK-101")
        .and_then(|plan| plan.mission.clone())
}

#[laravel::test]
async fn the_stream_resends_plans_only_when_they_change(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let fleet = app.resolve::<Fleet>().await;

    fleet.refresh(SystemLoad::default()).await?;
    let first = fleet.plans().revision;
    fleet.refresh(SystemLoad::default()).await?;
    assert_eq!(fleet.plans().revision, first, "nothing changed, nothing to resend");

    let visit = dock_operations::dispatch("TRK-101", "D-03", Operation::Unloading, 2, "cargo.returns").await?;
    fleet.refresh(SystemLoad::default()).await?;
    assert_eq!(fleet.plans().revision, first + 1);
    assert_eq!(
        truck_mission(&fleet).map(|mission| mission.code),
        Some(visit.truck_mission.clone())
    );

    app.post(format!("/waretrack/missions/{}/pause", visit.truck_mission))
        .await
        .assert_redirect();
    fleet.refresh(SystemLoad::default()).await?;
    assert_eq!(fleet.plans().revision, first + 2, "a pause reaches every screen");
    assert!(truck_mission(&fleet).is_some_and(|mission| mission.paused_at.is_some()));

    Ok(())
}

#[laravel::test]
async fn the_frame_places_every_actor_on_site_and_leaves_out_trucks_away(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;
    let fleet = app.resolve::<Fleet>().await;

    fleet.refresh(SystemLoad::default()).await?;
    let frame = fleet.frame();
    let plans = fleet.plans();
    let on_site: Vec<&str> = plans
        .actors
        .iter()
        .filter(|plan| plan.mission.is_some() || plan.actor.home_x.is_some())
        .map(|plan| plan.actor.code.as_str())
        .collect();
    let framed: Vec<&str> = frame.actors.iter().map(|actor| actor.code.as_str()).collect();

    assert_eq!(frame.revision, plans.revision);
    assert_eq!(framed, on_site);
    assert!(
        framed.len() < plans.actors.len(),
        "trucks still on the road are not drawn"
    );

    Ok(())
}
