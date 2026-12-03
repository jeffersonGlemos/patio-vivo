use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;
use laravel::task;
use serde_json::json;

use super::realtime::TICKS;

pub async fn show() -> EventStream {
    EventStream::channel(async move |sender| {
        for n in 1..=TICKS {
            sender
                .send(Event::new("tick", Json(json!({ "n": n, "of": TICKS }))))
                .await?;
            task::sleep(1.seconds()).await;
        }

        Ok(())
    })
}
