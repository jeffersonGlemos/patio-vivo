use laravel::model::{BelongsTo, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Stock, Warehouse};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    Picking,
    Reserve,
}

#[model]
pub struct Location {
    pub id: u64,
    pub code: String,
    pub warehouse_id: u64,
    pub aisle: i32,
    pub side: String,
    pub bay: i32,
    pub level: i32,
    pub kind: LocationKind,
    pub width_cm: f64,
    pub height_cm: f64,
    pub depth_cm: f64,
    pub max_weight_kg: f64,
    pub node_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub warehouse: BelongsTo<Warehouse>,
    #[has_many]
    pub stock: HasMany<Stock>,
}

impl Location {
    pub fn volume_m3(&self) -> f64 {
        self.width_cm * self.height_cm * self.depth_cm / 1_000_000.0
    }
}
