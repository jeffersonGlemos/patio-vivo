//! Goods coming in: where each pallet can go, the trips that take it there, and the board every
//! screen follows.

use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::support::lang::Text;

/// Share of a slot's volume a pallet can really use, once the gaps between cartons count.
pub const USABLE_VOLUME: f64 = 0.9;

/// A slot that can take more of one product, and how much room it has left.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Candidate {
    pub location_id: i64,
    pub code: String,
    pub free_m3: f64,
    pub free_kg: f64,
}

/// Slots in `warehouse_id` that may take `product_id`, best first. A slot holds one product, so
/// only empty slots and slots of the same product qualify, with room counted after the stock in
/// them and the pallets other receipts are still bringing. Slots that already hold the product
/// come first, then empty ones in a rack column that holds it, then the nearest to `staging`;
/// a pick face is only topped up, never opened for a new product.
pub async fn candidates(product_id: i64, warehouse_id: i64, staging: &str) -> laravel::Result<Vec<Candidate>> {
    db::query!(
        "WITH load AS (
             SELECT s.location_id, s.product_id,
                    s.quantity * p.width_cm * p.height_cm * p.depth_cm / 1e6 AS m3, s.quantity * p.weight_kg AS kg
             FROM stock s JOIN products p ON p.id = s.product_id
             WHERE s.quantity > 0
             UNION ALL
             SELECT rp.location_id, rl.product_id,
                    rp.quantity * p.width_cm * p.height_cm * p.depth_cm / 1e6, rp.quantity * p.weight_kg
             FROM receipt_pallets rp
             JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
             JOIN products p ON p.id = rl.product_id
             WHERE rp.posted_at IS NULL
         ),
         usage AS (
             SELECT location_id, SUM(m3) AS m3, SUM(kg) AS kg,
                    bool_and(product_id = {product_id}) AS only_this, bool_or(product_id = {product_id}) AS holds
             FROM load GROUP BY location_id
         )
         SELECT l.id AS location_id, l.code,
                l.width_cm * l.height_cm * l.depth_cm / 1e6 * {USABLE_VOLUME} - COALESCE(u.m3, 0) AS free_m3,
                l.max_weight_kg - COALESCE(u.kg, 0) AS free_kg
         FROM locations l
         LEFT JOIN usage u ON u.location_id = l.id
         CROSS JOIN (SELECT geom FROM yard_nodes WHERE code = {staging}) stg
         WHERE l.warehouse_id = {warehouse_id}
           AND COALESCE(u.only_this, true)
           AND (l.kind = 'reserve' OR COALESCE(u.holds, false))
         ORDER BY COALESCE(u.holds, false) DESC,
                  EXISTS (SELECT 1 FROM stock s JOIN locations c ON c.id = s.location_id
                          WHERE s.product_id = {product_id} AND s.quantity > 0 AND c.warehouse_id = l.warehouse_id
                            AND c.aisle = l.aisle AND c.side = l.side AND c.bay = l.bay) DESC,
                  ST_Distance(ST_Force2D(l.geom), stg.geom), l.level, l.code"
    )
    .select_as()
    .await
}

/// A received line with what one unit of it takes up.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct LineToPlace {
    pub id: i64,
    pub product_id: i64,
    pub expected: i32,
    pub volume_m3: f64,
    pub weight_kg: f64,
}

pub async fn lines_to_place(receipt_id: i64) -> laravel::Result<Vec<LineToPlace>> {
    db::query!(
        "SELECT rl.id, rl.product_id, rl.expected,
                p.width_cm * p.height_cm * p.depth_cm / 1e6 AS volume_m3, p.weight_kg
         FROM receipt_lines rl JOIN products p ON p.id = rl.product_id
         WHERE rl.receipt_id = {receipt_id} ORDER BY rl.id"
    )
    .select_as()
    .await
}

/// One pallet's trip from the staging area to its slot.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct PutawayTrip {
    pub id: i64,
    pub number: i32,
    pub node: String,
    pub location: String,
    pub level: i32,
    pub quantity: i32,
    pub product: String,
}

pub async fn putaway_trips(receipt_id: i64) -> laravel::Result<Vec<PutawayTrip>> {
    db::query!(
        "SELECT rp.id, rp.number, n.code AS node, l.code AS location, l.level, rp.quantity, p.name AS product
         FROM receipt_pallets rp
         JOIN locations l ON l.id = rp.location_id
         JOIN yard_nodes n ON n.id = l.node_id
         JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
         JOIN products p ON p.id = rl.product_id
         WHERE rp.receipt_id = {receipt_id} AND rp.quantity > 0
         ORDER BY rp.number"
    )
    .select_as()
    .await
}

/// The docks a warehouse receives at: its own, or Warehouse B's for the cold room, which has none.
pub async fn docks_for(warehouse_id: i64) -> laravel::Result<Vec<String>> {
    let rows: Vec<(String,)> = db::query!(
        "SELECT d.code FROM docks d
         WHERE d.warehouse_id = {warehouse_id}
            OR (NOT EXISTS (SELECT 1 FROM docks x WHERE x.warehouse_id = {warehouse_id})
                AND d.warehouse_id = (SELECT id FROM warehouses WHERE code = 'WH-B'))
         ORDER BY d.code"
    )
    .select_as()
    .await?;

    Ok(rows.into_iter().map(|(code,)| code).collect())
}

/// What a supplier might send a warehouse: products it already keeps, with how many units fill
/// one slot.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Restock {
    pub sku: String,
    pub per_slot: i32,
}

pub async fn restockable(warehouse: &str) -> laravel::Result<Vec<Restock>> {
    db::query!(
        "SELECT p.sku,
                GREATEST(1, floor(LEAST(0.95 * 1.05 * {USABLE_VOLUME} / (p.width_cm * p.height_cm * p.depth_cm / 1e6),
                                        900 / p.weight_kg)))::int AS per_slot
         FROM products p
         WHERE EXISTS (SELECT 1 FROM stock s JOIN locations l ON l.id = s.location_id
                       JOIN warehouses w ON w.id = l.warehouse_id
                       WHERE s.product_id = p.id AND w.code = {warehouse})
         ORDER BY p.sku"
    )
    .select_as()
    .await
}

/// When the pallet a step waits on lands in its slot; nothing once it is stored, while its trip
/// is paused the time stays unknown.
#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct PalletLanding {
    pub stored_at: Option<Timestamp>,
    pub paused: bool,
}

pub async fn landing(pallet_id: i64) -> laravel::Result<Option<PalletLanding>> {
    db::query!(
        "SELECT rp.stored_at,
                EXISTS (SELECT 1 FROM missions m WHERE m.receipt_id = rp.receipt_id AND m.paused_at IS NOT NULL) AS paused
         FROM receipt_pallets rp WHERE rp.id = {pallet_id}"
    )
    .select_one_as()
    .await
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardLine {
    pub sku: String,
    pub name: String,
    pub lot: String,
    pub expected: i32,
    pub planned: i32,
    pub counted: Option<i32>,
}

/// Where a pallet is right now: on the truck, in the staging area, on the forklift, or in its slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPallet {
    pub number: i32,
    pub location: String,
    pub sku: String,
    pub quantity: i32,
    pub staged: bool,
    pub taken: bool,
    pub stored: bool,
    /// Its units count in the slot's stock.
    pub posted: bool,
}

/// A receipt as the screens show it, with everyone working on it and every pallet's whereabouts.
#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptCard {
    pub code: String,
    pub supplier: String,
    pub warehouse: String,
    pub status: String,
    #[db(json)]
    pub note: Option<Text>,
    pub dock: Option<String>,
    pub truck: Option<String>,
    pub forklift: Option<String>,
    pub checker: Option<String>,
    pub created_at: Timestamp,
    pub stored_at: Option<Timestamp>,
    #[db(json)]
    pub lines: Vec<BoardLine>,
    #[db(json)]
    pub pallets: Vec<BoardPallet>,
}

/// Open receipts plus the last few finished, newest first. A pallet's moments are read against
/// the clock, held back while the receipt's work is paused.
pub async fn board() -> laravel::Result<Vec<ReceiptCard>> {
    db::query!(
        "SELECT r.code, r.supplier, w.code AS warehouse, r.status::text AS status, r.note,
                d.code AS dock, tr.code AS truck, fl.code AS forklift, ck.code AS checker,
                r.created_at, r.stored_at,
                COALESCE((SELECT json_agg(json_build_object('sku', p.sku, 'name', p.name, 'lot', rl.lot,
                                                            'expected', rl.expected, 'planned', rl.planned,
                                                            'counted', rl.counted) ORDER BY rl.id)
                          FROM receipt_lines rl JOIN products p ON p.id = rl.product_id
                          WHERE rl.receipt_id = r.id), '[]') AS lines,
                COALESCE((SELECT json_agg(json_build_object('number', rp.number, 'location', l.code, 'sku', p.sku,
                                                            'quantity', rp.quantity,
                                                            'staged', COALESCE(rp.staged_at <= clock.at, false),
                                                            'taken', COALESCE(rp.taken_at <= clock.at, false),
                                                            'stored', COALESCE(rp.stored_at <= clock.at, false),
                                                            'posted', rp.posted_at IS NOT NULL) ORDER BY rp.number)
                          FROM receipt_pallets rp
                          JOIN locations l ON l.id = rp.location_id
                          JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
                          JOIN products p ON p.id = rl.product_id
                          WHERE rp.receipt_id = r.id), '[]') AS pallets
         FROM receipts r
         JOIN warehouses w ON w.id = r.warehouse_id
         CROSS JOIN LATERAL (
             SELECT LEAST(now(), COALESCE((SELECT min(m.paused_at) FROM missions m WHERE m.receipt_id = r.id), now())) AS at
         ) clock
         LEFT JOIN docks d ON d.id = r.dock_id
         LEFT JOIN vehicles tr ON tr.id = r.truck_id
         LEFT JOIN vehicles fl ON fl.id = r.forklift_id
         LEFT JOIN workers ck ON ck.id = r.checker_id
         WHERE r.status NOT IN ('stored', 'cancelled')
            OR r.id IN (SELECT id FROM receipts WHERE status IN ('stored', 'cancelled')
                        ORDER BY updated_at DESC LIMIT 6)
         ORDER BY r.id DESC"
    )
    .select_as()
    .await
}
