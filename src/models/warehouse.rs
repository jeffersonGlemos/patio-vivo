use laravel::model::{HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Dock, Location};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WarehouseKind {
    Dry,
    Crossdock,
    Cold,
}

#[model]
pub struct Warehouse {
    pub id: u64,
    pub code: String,
    pub name: String,
    pub kind: WarehouseKind,
    pub temp_min_c: Option<f64>,
    pub temp_max_c: Option<f64>,
    pub height_m: f64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub docks: HasMany<Dock>,
    #[has_many]
    pub locations: HasMany<Location>,
}
