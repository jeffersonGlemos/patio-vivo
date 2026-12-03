use laravel::db::Json;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Vehicle, Worker};
use crate::support::lang::Text;
use crate::support::motion::Route;

#[model]
pub struct Mission {
    pub id: u64,
    pub code: String,
    pub vehicle_id: Option<u64>,
    pub worker_id: Option<u64>,
    pub order_id: Option<u64>,
    pub purpose: String,
    pub label: Json<Text>,
    pub route: Json<Route>,
    pub length_m: f64,
    pub speed_mps: f64,
    pub started_at: Timestamp,
    pub paused_at: Option<Timestamp>,
    #[default]
    pub paused_ms: i64,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub vehicle: BelongsTo<Option<Vehicle>>,
    #[belongs_to]
    pub worker: BelongsTo<Option<Worker>>,
}
