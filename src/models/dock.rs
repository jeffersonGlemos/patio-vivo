use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Warehouse;

#[model]
pub struct Dock {
    pub id: u64,
    pub code: String,
    pub name: String,
    pub warehouse_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub warehouse: BelongsTo<Warehouse>,
}
