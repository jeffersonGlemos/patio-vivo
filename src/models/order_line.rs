use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Order, Product};

#[model]
pub struct OrderLine {
    pub id: u64,
    pub order_id: u64,
    pub product_id: u64,
    pub quantity: i32,
    #[default]
    pub reserved: i32,
    #[default]
    pub picked: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
}
