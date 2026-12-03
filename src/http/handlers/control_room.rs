use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::session::Session;

use crate::models::Simulation;
use crate::repositories::{activities, catalog, locations, missions, site};
use crate::services::fleet::Fleet;
use crate::services::telemetry::Telemetry;
use crate::support::viewer::Viewer;

/// The control room: the same live yard as the viewer, plus the levers that change it.
pub async fn show(fleet: Inject<Fleet>, telemetry: Inject<Telemetry>, session: Session) -> laravel::Result<Page> {
    let site = site::layout().await?;
    let locations = locations::inventory().await?;
    fleet.refresh(telemetry.latest()).await?;
    let plans = (*fleet.plans()).clone();
    let frame = (*fleet.frame()).clone();
    let viewer = Viewer::for_session(&session);
    let simulation = Simulation::current().await?;
    let activities = activities::latest(80).await?;
    let missions = missions::recent(150).await?;
    let products = catalog::products().await?;

    Ok(inertia::render(
        "ControlRoom",
        props! { site, locations, fleet => plans, frame, viewer, simulation, activities, missions, products },
    ))
}
