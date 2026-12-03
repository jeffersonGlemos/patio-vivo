//! Read-side queries over storage locations: spatial and aggregate SQL that typed model queries
//! can't express.

use laravel::db;
use serde::{Deserialize, Serialize};

/// A storage slot placed in the site plan, with what it holds and how full it is.
#[derive(Debug, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SlotInventory {
    pub code: String,
    pub warehouse: String,
    pub aisle: i32,
    pub side: String,
    pub bay: i32,
    pub level: i32,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub capacity_m3: f64,
    pub max_weight_kg: f64,
    pub used_m3: f64,
    pub weight_kg: f64,
    #[db(json)]
    pub lines: Vec<StockLine>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockLine {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub lot: String,
    pub quantity: i32,
    pub reserved: i32,
    pub expires_on: Option<String>,
}

/// Every slot with its position, fill level and stock lines, aggregated in one round trip.
pub async fn inventory() -> laravel::Result<Vec<SlotInventory>> {
    db::query!(
        "SELECT l.code, w.code AS warehouse, l.aisle, l.side, l.bay, l.level, l.kind,
                ST_X(l.geom) AS x, ST_Y(l.geom) AS y, ST_Z(l.geom) AS z,
                l.width_cm * l.height_cm * l.depth_cm / 1e6 AS capacity_m3, l.max_weight_kg,
                COALESCE(SUM(s.quantity * p.width_cm * p.height_cm * p.depth_cm / 1e6), 0) AS used_m3,
                COALESCE(SUM(s.quantity * p.weight_kg), 0) AS weight_kg,
                COALESCE(json_agg(json_build_object(
                    'sku', p.sku, 'name', p.name, 'category', p.category, 'lot', s.lot,
                    'quantity', s.quantity, 'reserved', s.reserved, 'expiresOn', s.expires_on
                ) ORDER BY s.quantity DESC) FILTER (WHERE s.id IS NOT NULL), '[]') AS lines
         FROM locations l
         JOIN warehouses w ON w.id = l.warehouse_id
         LEFT JOIN stock s ON s.location_id = l.id
         LEFT JOIN products p ON p.id = s.product_id
         GROUP BY l.id, w.code
         ORDER BY l.code"
    )
    .select_as()
    .await
}
