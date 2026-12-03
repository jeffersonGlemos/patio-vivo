//! Products as the control room lists them, with the stock held across slots.

use laravel::db;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ProductRow {
    pub sku: String,
    pub name: String,
    pub category: String,
    /// `ambient` or `chilled`.
    pub storage: String,
    pub volume_l: f64,
    pub weight_kg: f64,
    pub quantity: i64,
    pub reserved: i64,
    pub slots: i64,
}

pub async fn products() -> laravel::Result<Vec<ProductRow>> {
    db::query!(
        "SELECT p.sku, p.name, p.category, p.storage,
                p.width_cm * p.height_cm * p.depth_cm / 1000.0 AS volume_l, p.weight_kg,
                COALESCE(sum(s.quantity), 0)::bigint AS quantity,
                COALESCE(sum(s.reserved), 0)::bigint AS reserved,
                count(DISTINCT s.location_id) FILTER (WHERE s.quantity > 0) AS slots
         FROM products p LEFT JOIN stock s ON s.product_id = p.id
         GROUP BY p.id ORDER BY p.sku"
    )
    .select_as()
    .await
}
