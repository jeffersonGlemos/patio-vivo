use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{OrderLine, Warehouse};

/// Where an order is in its life, in the order it gets there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Received,
    Reserved,
    Picking,
    Packed,
    Loading,
    Shipped,
    Cancelled,
}

#[model]
pub struct Order {
    pub id: u64,
    pub code: String,
    pub customer: String,
    pub city: String,
    pub warehouse_id: u64,
    pub status: OrderStatus,
    pub note: Option<String>,
    #[default]
    pub volume_m3: f64,
    #[default]
    pub weight_kg: f64,
    #[default]
    pub pallets: i32,
    pub picker_id: Option<u64>,
    pub forklift_id: Option<u64>,
    pub truck_id: Option<u64>,
    pub dock_id: Option<u64>,
    #[default]
    pub awaiting_release: bool,
    pub shipped_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub warehouse: BelongsTo<Warehouse>,
    #[has_many]
    pub lines: HasMany<OrderLine>,
}
