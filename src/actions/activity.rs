//! Writes the activity log and tells every open screen, viewers and control room alike.

use laravel::broadcast;
use laravel::db;

use crate::repositories::activities::ActivityLine;
use crate::support::lang::Text;

/// The presence channel every screen joins; the log line rides on it as `activity.logged`.
pub const CHANNEL: &str = "waretrack";

pub async fn record(kind: &str, message: Text, subject: Option<&str>) -> laravel::Result<ActivityLine> {
    let json = serde_json::to_string(&message)?;
    let (id, created_at) = db::query!(
        "INSERT INTO activities (kind, message, subject, created_at)
         VALUES ({kind}, CAST({json} AS jsonb), {subject}, now())
         RETURNING id, created_at"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();

    let line = ActivityLine {
        id,
        kind: kind.into(),
        message,
        subject: subject.map(Into::into),
        created_at,
    };

    // The log is already saved; a screen that misses the push sees the line on its next load.
    if let Err(error) = broadcast::presence(CHANNEL)
        .send_now("activity.logged", serde_json::to_value(&line)?)
        .await
    {
        tracing::warn!(%error, "activity not broadcast");
    }

    Ok(line)
}
