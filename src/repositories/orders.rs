//! Orders as the warehouse works them: where each unit comes from, the walk to pick it, and the
//! board every screen follows.

use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Stock a line can draw on, first to expire first. Among equal dates, the picking face and the
/// lowest level come first so the picker reaches it without a forklift.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Allocation {
    pub stock_id: i64,
    pub location_id: i64,
    pub aisle: i32,
    pub bay: i32,
    pub available: i32,
}

/// Locks the rows, so call it inside the transaction that reserves them.
pub async fn allocations(product_id: i64, warehouse_id: i64) -> laravel::Result<Vec<Allocation>> {
    db::query!(
        "SELECT s.id AS stock_id, s.location_id, l.aisle, l.bay, s.quantity - s.reserved AS available
         FROM stock s JOIN locations l ON l.id = s.location_id
         WHERE s.product_id = {product_id} AND l.warehouse_id = {warehouse_id} AND s.quantity > s.reserved
         ORDER BY s.expires_on ASC NULLS LAST, (l.kind = 'picking') DESC, l.level, s.id
         FOR UPDATE OF s"
    )
    .select_as()
    .await
}

/// A stop on the picker's walk: the node in front of the slot and what to take from it.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct PickStop {
    pub id: i64,
    pub node: String,
    pub location: String,
    pub quantity: i32,
    pub product: String,
}

pub async fn pick_walk(order_id: i64) -> laravel::Result<Vec<PickStop>> {
    db::query!(
        "SELECT t.id, n.code AS node, l.code AS location, t.quantity, p.name AS product
         FROM pick_tasks t
         JOIN locations l ON l.id = t.location_id
         JOIN yard_nodes n ON n.id = l.node_id
         JOIN order_lines ol ON ol.id = t.order_line_id
         JOIN products p ON p.id = ol.product_id
         WHERE t.order_id = {order_id}
         ORDER BY t.sequence"
    )
    .select_as()
    .await
}

/// A line's unit size and count, for choosing boxes.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct LineVolume {
    pub volume_m3: f64,
    pub weight_kg: f64,
    pub quantity: i32,
}

pub async fn line_volumes(order_id: i64) -> laravel::Result<Vec<LineVolume>> {
    db::query!(
        "SELECT p.width_cm * p.height_cm * p.depth_cm / 1e6 AS volume_m3, p.weight_kg, ol.reserved AS quantity
         FROM order_lines ol JOIN products p ON p.id = ol.product_id
         WHERE ol.order_id = {order_id} AND ol.reserved > 0"
    )
    .select_as()
    .await
}

/// Products with stock to spare in a warehouse, for generating orders.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Available {
    pub sku: String,
    pub available: i64,
}

pub async fn available(warehouse: &str) -> laravel::Result<Vec<Available>> {
    db::query!(
        "SELECT p.sku, SUM(s.quantity - s.reserved)::bigint AS available
         FROM stock s
         JOIN products p ON p.id = s.product_id
         JOIN locations l ON l.id = s.location_id
         JOIN warehouses w ON w.id = l.warehouse_id
         WHERE w.code = {warehouse}
         GROUP BY p.sku HAVING SUM(s.quantity - s.reserved) > 0
         ORDER BY p.sku"
    )
    .select_as()
    .await
}

/// The docks an order can ship from: its warehouse's own, or Warehouse B's for the cold room,
/// which has none and opens onto it.
pub async fn docks_for(order_id: i64) -> laravel::Result<Vec<String>> {
    let rows: Vec<(String,)> = db::query!(
        "SELECT d.code FROM docks d, orders o
         WHERE o.id = {order_id}
           AND (d.warehouse_id = o.warehouse_id
                OR (NOT EXISTS (SELECT 1 FROM docks x WHERE x.warehouse_id = o.warehouse_id)
                    AND d.warehouse_id = (SELECT id FROM warehouses WHERE code = 'WH-B')))
         ORDER BY d.code"
    )
    .select_as()
    .await?;

    Ok(rows.into_iter().map(|(code,)| code).collect())
}

/// The latest end of any visit booked at a dock, so the next truck docks after it.
pub async fn dock_free_at(dock: &str) -> laravel::Result<Option<Timestamp>> {
    db::query!(
        "SELECT MAX(a.ends_at) FROM dock_appointments a JOIN docks d ON d.id = a.dock_id
         WHERE d.code = {dock}"
    )
    .scalar::<Option<Timestamp>>()
    .await
    .map(Option::flatten)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardLine {
    pub sku: String,
    pub name: String,
    pub quantity: i32,
    pub reserved: i32,
    pub picked: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardTask {
    pub location: String,
    pub sku: String,
    pub quantity: i32,
    pub picked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardBox {
    pub code: String,
    pub kind: String,
    pub fill_m3: f64,
    pub volume_m3: f64,
    pub weight_kg: f64,
}

/// An order as the screens show it, with everyone and everything working on it.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OrderCard {
    pub code: String,
    pub customer: String,
    pub city: String,
    pub warehouse: String,
    pub status: String,
    pub note: Option<String>,
    pub volume_m3: f64,
    pub weight_kg: f64,
    pub pallets: i32,
    pub picker: Option<String>,
    pub forklift: Option<String>,
    pub truck: Option<String>,
    pub dock: Option<String>,
    pub created_at: Timestamp,
    pub shipped_at: Option<Timestamp>,
    /// Packed and held until someone releases it for loading.
    pub awaiting_release: bool,
    #[db(json)]
    pub lines: Vec<BoardLine>,
    #[db(json)]
    pub tasks: Vec<BoardTask>,
    #[db(json)]
    pub boxes: Vec<BoardBox>,
}

/// Open orders plus the last few shipped or cancelled, newest first.
pub async fn board() -> laravel::Result<Vec<OrderCard>> {
    db::query!(
        "SELECT o.code, o.customer, o.city, w.code AS warehouse, o.status::text AS status, o.note,
                o.volume_m3, o.weight_kg, o.pallets,
                pk.code AS picker, fl.code AS forklift, tr.code AS truck, d.code AS dock,
                o.created_at, o.shipped_at, o.awaiting_release,
                COALESCE((SELECT json_agg(json_build_object('sku', p.sku, 'name', p.name, 'quantity', ol.quantity,
                                                            'reserved', ol.reserved, 'picked', ol.picked)
                                          ORDER BY ol.id)
                          FROM order_lines ol JOIN products p ON p.id = ol.product_id
                          WHERE ol.order_id = o.id), '[]') AS lines,
                COALESCE((SELECT json_agg(json_build_object('location', l.code, 'sku', p.sku, 'quantity', t.quantity,
                                                            'picked', t.picked_at <= LEAST(now(), COALESCE(
                                                                (SELECT min(m.paused_at) FROM missions m
                                                                 WHERE m.order_id = o.id AND m.worker_id IS NOT NULL),
                                                                now())))
                                          ORDER BY t.sequence)
                          FROM pick_tasks t
                          JOIN locations l ON l.id = t.location_id
                          JOIN order_lines ol ON ol.id = t.order_line_id
                          JOIN products p ON p.id = ol.product_id
                          WHERE t.order_id = o.id), '[]') AS tasks,
                COALESCE((SELECT json_agg(json_build_object('code', b.code, 'kind', b.kind, 'fillM3', b.fill_m3,
                                                            'volumeM3', b.volume_m3, 'weightKg', b.weight_kg)
                                          ORDER BY b.id)
                          FROM boxes b WHERE b.order_id = o.id), '[]') AS boxes
         FROM orders o
         JOIN warehouses w ON w.id = o.warehouse_id
         LEFT JOIN workers pk ON pk.id = o.picker_id
         LEFT JOIN vehicles fl ON fl.id = o.forklift_id
         LEFT JOIN vehicles tr ON tr.id = o.truck_id
         LEFT JOIN docks d ON d.id = o.dock_id
         WHERE o.status NOT IN ('shipped', 'cancelled')
            OR o.id IN (SELECT id FROM orders WHERE status IN ('shipped', 'cancelled')
                        ORDER BY updated_at DESC LIMIT 8)
         ORDER BY o.id DESC"
    )
    .select_as()
    .await
}
