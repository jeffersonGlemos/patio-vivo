use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Location, Product};

#[model(table = "stock")]
pub struct Stock {
    pub id: u64,
    pub location_id: u64,
    pub product_id: u64,
    pub lot: String,
    pub expires_on: Option<Date>,
    pub quantity: i32,
    #[default]
    pub reserved: i32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub location: BelongsTo<Location>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
}

impl Stock {
    pub fn available(&self) -> i32 {
        self.quantity - self.reserved
    }
}
