//! The activity log, newest first.

use laravel::db;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::support::lang::Text;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ActivityLine {
    pub id: i64,
    /// `order`, `mission`, `dock`, `notice` or `simulation`.
    pub kind: String,
    #[db(json)]
    pub message: Text,
    /// The code the line is about, such as `PED-00004` or `MIS-00218`.
    pub subject: Option<String>,
    pub created_at: Timestamp,
}

pub async fn latest(limit: i64) -> laravel::Result<Vec<ActivityLine>> {
    db::query!("SELECT id, kind, message, subject, created_at FROM activities ORDER BY id DESC LIMIT {limit}")
        .select_as()
        .await
}
