use laravel::model::{HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Stock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProductStorage {
    Ambient,
    Chilled,
}

#[model]
pub struct Product {
    pub id: u64,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub width_cm: f64,
    pub height_cm: f64,
    pub depth_cm: f64,
    pub weight_kg: f64,
    pub storage: ProductStorage,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub stock: HasMany<Stock>,
}

impl Product {
    pub fn volume_m3(&self) -> f64 {
        self.width_cm * self.height_cm * self.depth_cm / 1_000_000.0
    }
}
