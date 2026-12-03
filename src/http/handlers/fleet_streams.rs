use laravel::container::Inject;
use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;

use crate::services::fleet::Fleet;

/// Sends the plans whenever they change, then the shared frame every tick.
pub async fn show(fleet: Inject<Fleet>) -> EventStream {
    EventStream::channel(async move |sender| {
        let mut frames = fleet.subscribe();
        let mut sent_revision = 0;

        loop {
            let frame = frames.borrow_and_update().clone();
            let plans = fleet.plans();

            if plans.revision != sent_revision {
                sender.send(Event::new("plans", Json(&*plans))).await?;
                sent_revision = plans.revision;
            }
            sender.send(Event::new("frame", Json(&*frame))).await?;

            if frames.changed().await.is_err() {
                return Ok(());
            }
        }
    })
}
