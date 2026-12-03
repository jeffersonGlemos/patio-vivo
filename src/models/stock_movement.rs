use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Product;

#[model]
pub struct StockMovement {
    pub id: u64,
    pub product_id: u64,
    pub lot: String,
    pub from_location_id: Option<u64>,
    pub to_location_id: Option<u64>,
    pub quantity: i32,
    pub reason: String,
    pub reference: Option<String>,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
}
