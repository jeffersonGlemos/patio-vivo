use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::session::Session;

use crate::repositories::{locations, site};
use crate::services::fleet::Fleet;
use crate::services::telemetry::Telemetry;
use crate::support::viewer::Viewer;

pub async fn show(fleet: Inject<Fleet>, telemetry: Inject<Telemetry>, session: Session) -> laravel::Result<Page> {
    let site = site::layout().await?;
    let locations = locations::inventory().await?;
    fleet.refresh(telemetry.latest()).await?;
    let plans = (*fleet.plans()).clone();
    let frame = (*fleet.frame()).clone();
    let viewer = Viewer::for_session(&session);

    Ok(inertia::render(
        "WareTrack",
        props! { site, locations, fleet => plans, frame, viewer },
    ))
}
