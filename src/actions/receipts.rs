//! Goods coming in. Each function is one step of `ReceiveGoods`: a slot is suggested for every
//! pallet before the truck arrives, the truck is unloaded at a dock, a checker counts what came
//! off it, and a forklift carries each pallet to its slot, whose stock grows the moment the
//! pallet is set down.

use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::actions::activity;
use crate::actions::dock_operations::{self, Operation, VisitRequest};
use crate::actions::missions::{self, DispatchError, Leg};
use crate::repositories::{orders, receipts, routing};
use crate::support::lang::{self, Text};

/// The standard slot the seeder builds: 95 × 105 × 100 cm, up to a tonne on a reserve level.
const SLOT_M3: f64 = 0.95 * 1.05 * 1.0;
const SLOT_KG: f64 = 1000.0;
/// A checker's look at the staging area: getting started, then each pallet's labels and cartons.
const CHECK_S: f64 = 20.0;
const CHECK_PER_PALLET_S: f64 = 8.0;
/// A forklift lifting a pallet off the floor, and raising it to a slot one level at a time.
const PICK_UP_S: f64 = 15.0;
const LIFT_S: f64 = 12.0;
const LIFT_PER_LEVEL_S: f64 = 6.0;

#[derive(Debug, thiserror::Error)]
pub enum ReceiptError {
    #[error("{}", lang::error("errors.unknown_warehouse", &[("warehouse", .0)]))]
    UnknownWarehouse(String),
    #[error("{}", lang::error("errors.unknown_sku", &[("sku", .0)]))]
    UnknownSku(String),
    #[error("{}", lang::error("errors.nothing_to_restock", &[("warehouse", .0)]))]
    NothingToRestock(String),
    #[error("{}", lang::error("errors.no_dock_receipt", &[("receipt", .0)]))]
    NoDock(String),
}

/// Records what a supplier announced; `ReceiveGoods` takes it from there. Perishable goods get a
/// shelf life, everything gets a lot of its own.
pub async fn create(warehouse: &str, supplier: &str, lines: &[(String, i32)]) -> laravel::Result<i64> {
    let warehouse_id = db::query!("SELECT id FROM warehouses WHERE code = {warehouse}")
        .scalar::<i64>()
        .await?
        .ok_or_else(|| ReceiptError::UnknownWarehouse(warehouse.into()))?;

    let (id, code) = db::transaction(async |tx| {
        let id = db::query!(
            tx,
            "INSERT INTO receipts (code, supplier, warehouse_id, created_at, updated_at)
             VALUES (md5(random()::text), {supplier}, {warehouse_id}, now(), now())
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .unwrap_or_default();
        let code = format!("REC-{id:05}");
        db::query!(tx, "UPDATE receipts SET code = {code} WHERE id = {id}")
            .update()
            .await?;

        for (index, (sku, quantity)) in lines.iter().enumerate() {
            let lot = format!("{code}-{}", index + 1);
            let inserted = db::query!(
                tx,
                "INSERT INTO receipt_lines (receipt_id, product_id, lot, expires_on, expected, created_at, updated_at)
                 SELECT {id}, p.id, {lot},
                        CASE WHEN p.storage = 'chilled' THEN CURRENT_DATE + (20 + {id} % 40)::int
                             WHEN p.category IN ('Bebidas', 'Mercearia', 'Pet') THEN CURRENT_DATE + (90 + {id} % 120)::int
                        END,
                        {quantity}, now(), now()
                 FROM products p WHERE p.sku = {sku}"
            )
            .insert()
            .await?;
            if inserted.rows_affected() == 0 {
                return Err(ReceiptError::UnknownSku(sku.clone()).into());
            }
        }

        Ok((id, code))
    })
    .await?;

    activity::record(
        "receipt",
        Text::key("activity.receipt_created")
            .with("receipt", code.clone())
            .with("supplier", supplier)
            .with("warehouse", Text::key(format!("warehouse.name.{warehouse}"))),
        Some(&code),
    )
    .await?;

    Ok(id)
}

/// A delivery of a few products the warehouse already keeps, about a slot's worth of each.
pub async fn random(warehouse: &str) -> laravel::Result<i64> {
    let products = receipts::restockable(warehouse).await?;
    if products.is_empty() {
        return Err(ReceiptError::NothingToRestock(warehouse.into()).into());
    }

    let seed = db::query!("SELECT floor(random() * 1e9)::bigint")
        .scalar::<i64>()
        .await?
        .unwrap_or_default()
        .unsigned_abs() as usize;
    let count = (2 + seed % 2).min(products.len());
    let lines: Vec<(String, i32)> = (0..count)
        .map(|index| {
            let product = &products[(seed / 7 + index * 17) % products.len()];
            // Between half a slot and a slot and a half.
            let share = 0.5 + ((seed / 13 + index * 29) % 11) as f64 / 10.0;
            let quantity = ((f64::from(product.per_slot) * share).round() as i32).max(1);
            (product.sku.clone(), quantity)
        })
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_iter()
        .collect();
    let supplier = SUPPLIERS[seed % SUPPLIERS.len()];

    create(warehouse, supplier, &lines).await
}

const SUPPLIERS: [&str; 6] = [
    "Distribuidora Paulista",
    "Laticínios Serra Verde",
    "Indústria Alimentos Sul",
    "Bebidas Rio Claro",
    "Atacado Nordeste",
    "Pet Nutri",
];

/// Where the next pallet of a line goes, among slots ranked best first with the units each has
/// room for, and how many units it carries. The best slot that takes everything left wins;
/// otherwise the roomiest, so the line needs as few pallets as it can. A slot with room for
/// fewer than `smallest` units is passed over unless that finishes the line.
pub fn next_pallet(room: &[i32], remaining: i32, smallest: i32) -> Option<(usize, i32)> {
    if let Some(index) = room.iter().position(|&units| units >= remaining) {
        return Some((index, remaining));
    }

    room.iter()
        .enumerate()
        .filter(|&(_, &units)| units >= smallest.min(remaining) && units > 0)
        .max_by_key(|&(index, &units)| (units, std::cmp::Reverse(index)))
        .map(|(index, &units)| (index, units))
}

/// Suggests a slot for every pallet by volume and weight, before the truck arrives, so the
/// pallets wait for no one at the staging area. Units with nowhere to go stay on the truck; a
/// receipt that fits nowhere is cancelled. Returns the number of pallets.
pub async fn plan_putaway(receipt_id: i64) -> laravel::Result<u32> {
    let (code, warehouse_id): (String, i64) =
        db::query!("SELECT code, warehouse_id FROM receipts WHERE id = {receipt_id}")
            .select_one_as()
            .await?
            .unwrap_or_default();
    let docks = receipts::docks_for(warehouse_id).await?;
    // Suggestions are measured from the staging area the goods will most likely cross.
    let staging = format!("{}-STG", docks.first().map_or("D-01", String::as_str));

    let (pallets, left) = db::transaction(async |_| {
        // Receipts planned at the same moment must not promise the same room twice.
        db::query!("SELECT pg_advisory_xact_lock(8001)").statement().await?;

        let mut number = 0;
        let mut left: Vec<(String, i32)> = Vec::new();
        for line in receipts::lines_to_place(receipt_id).await? {
            let mut remaining = line.expected;
            // A full reserve slot's worth of this product: no pallet is opened for less than a
            // quarter of it, unless that is all the line has left.
            let full = (SLOT_M3 * receipts::USABLE_VOLUME / line.volume_m3)
                .min(SLOT_KG / line.weight_kg)
                .floor() as i32;
            let smallest = (full / 4).max(1);
            while remaining > 0 {
                let slots = receipts::candidates(line.product_id, warehouse_id, &staging).await?;
                let room: Vec<i32> = slots
                    .iter()
                    .map(|slot| (slot.free_m3 / line.volume_m3).min(slot.free_kg / line.weight_kg).floor().max(0.0) as i32)
                    .collect();
                let Some((index, quantity)) = next_pallet(&room, remaining, smallest) else {
                    break;
                };
                remaining -= quantity;
                number += 1;
                let location_id = slots[index].location_id;
                db::query!(
                    "INSERT INTO receipt_pallets (receipt_id, receipt_line_id, location_id, number, quantity, created_at, updated_at)
                     VALUES ({receipt_id}, {line.id}, {location_id}, {number}, {quantity}, now(), now())"
                )
                .insert()
                .await?;
            }
            let planned = line.expected - remaining;
            db::query!("UPDATE receipt_lines SET planned = {planned}, updated_at = now() WHERE id = {line.id}")
                .update()
                .await?;
            if remaining > 0 {
                let sku = db::query!("SELECT sku FROM products WHERE id = {line.product_id}")
                    .scalar::<String>()
                    .await?
                    .unwrap_or_default();
                left.push((sku, remaining));
            }
        }

        let note = left.first().map(|(sku, units)| {
            Text::key("receipt.note.no_space")
                .with("units", *units)
                .with("sku", sku.clone())
        });
        let note = serde_json::to_string(&note)?;
        let status = if number == 0 { "cancelled" } else { "scheduled" };
        db::query!(
            "UPDATE receipts SET status = {status}, note = CAST({note} AS jsonb), updated_at = now() WHERE id = {receipt_id}"
        )
        .update()
        .await?;

        Ok((number as u32, left))
    })
    .await?;

    let message = if pallets == 0 {
        Text::key("activity.receipt_no_space").with("receipt", code.clone())
    } else {
        Text::key("activity.receipt_planned")
            .with("receipt", code.clone())
            .with("pallets", pallets)
            .with("left", left.iter().map(|(_, units)| *units).sum::<i32>())
    };
    activity::record("receipt", message, Some(&code)).await?;

    Ok(pallets)
}

/// Books the dock that frees up first with the truck that can reach it soonest, and notes when
/// each pallet will be set down in the staging area.
pub async fn book_dock(receipt_id: i64) -> laravel::Result<dock_operations::Visit> {
    let (code, warehouse_id, pallets): (String, i64, i64) = db::query!(
        "SELECT r.code, r.warehouse_id, (SELECT count(*) FROM receipt_pallets p WHERE p.receipt_id = r.id)
         FROM receipts r WHERE r.id = {receipt_id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();

    let now = laravel::now().timestamp();
    let mut dock = None;
    for candidate in receipts::docks_for(warehouse_id).await? {
        let free = orders::dock_free_at(&candidate).await?.unwrap_or(now).max(now);
        if dock.as_ref().is_none_or(|(_, at)| free < *at) {
            dock = Some((candidate, free));
        }
    }
    let (dock, _) = dock.ok_or_else(|| ReceiptError::NoDock(code.clone()))?;

    let bay = format!("{dock}-BAY");
    let node = routing::node(&bay)
        .await?
        .ok_or_else(|| DispatchError::NoStart(bay.clone()))?;
    let truck = missions::soonest_free("truck", [node.x, node.y], now)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor("truck".into()))?;

    let visit = dock_operations::book(VisitRequest {
        truck: &truck.code,
        dock: &dock,
        operation: Operation::Unloading,
        pallets: pallets.max(1) as u32,
        yard: &format!("{dock}-STG"),
        from: (!truck.located).then_some("HW-W"),
        exit: "HW-E",
        cargo: Text::from(code.clone()),
        purpose: "receipt",
        order_id: None,
    })
    .await?;

    db::transaction(async |_| {
        link_missions(receipt_id, &[&visit.truck_mission, &visit.forklift_mission]).await?;
        for (index, staged_at) in visit.pallets_at.iter().enumerate() {
            let number = index as i32 + 1;
            db::query!(
                "UPDATE receipt_pallets SET staged_at = {staged_at}, updated_at = now()
                 WHERE receipt_id = {receipt_id} AND number = {number}"
            )
            .update()
            .await?;
        }
        let truck_code = &truck.code;
        db::query!(
            "UPDATE receipts SET status = 'unloading', updated_at = now(),
                    truck_id = (SELECT id FROM vehicles WHERE code = {truck_code}),
                    dock_id = (SELECT id FROM docks WHERE code = {dock})
             WHERE id = {receipt_id}"
        )
        .update()
        .await?;

        Ok(())
    })
    .await?;

    activity::record(
        "receipt",
        Text::key("activity.receipt_unloading")
            .with("receipt", code.clone())
            .with("truck", truck.code.clone())
            .with("dock", dock.trim_start_matches("D-"))
            .with("pallets", pallets as u32)
            .with("forklift", visit.forklift.clone()),
        Some(&code),
    )
    .await?;

    Ok(visit)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Errand {
    pub actor: String,
    pub mission: String,
}

/// Sends the picker who can reach the staging area soonest to count what came off the truck.
pub async fn send_checker(receipt_id: i64) -> laravel::Result<Errand> {
    let (code, dock, pallets) = staging_of(receipt_id).await?;
    let staging = format!("{dock}-STG");
    let node = routing::node(&staging)
        .await?
        .ok_or_else(|| DispatchError::NoStart(staging.clone()))?;

    let now = laravel::now().timestamp();
    let checker = missions::soonest_free("picker", [node.x, node.y], now)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor("picker".into()))?;
    let legs = [Leg::to(&staging).wait(
        CHECK_S + CHECK_PER_PALLET_S * pallets as f64,
        Text::key("stop.checking_receipt")
            .with("receipt", code.clone())
            .with("pallets", pallets),
    )];
    let planned = missions::plan(&checker.code, None, &legs, checker.free_at).await?;
    let mission = missions::schedule(
        &planned,
        "receipt",
        &Text::key("mission.checking_receipt")
            .with("receipt", code.clone())
            .with("dock", dock.trim_start_matches("D-")),
        checker.free_at,
        None,
    )
    .await?;

    let checker_code = &checker.code;
    db::transaction(async |_| {
        link_missions(receipt_id, &[&mission]).await?;
        db::query!(
            "UPDATE receipts SET status = 'checking', updated_at = now(),
                    checker_id = (SELECT id FROM workers WHERE code = {checker_code})
             WHERE id = {receipt_id}"
        )
        .update()
        .await?;

        Ok(())
    })
    .await?;

    activity::record(
        "receipt",
        Text::key("activity.receipt_checking")
            .with("receipt", code.clone())
            .with("checker", checker.code.clone())
            .with("pallets", pallets),
        Some(&code),
    )
    .await?;

    Ok(Errand {
        actor: checker.code,
        mission,
    })
}

/// The count at the staging area. Every third delivery comes up a few units short on one line;
/// the missing units come off that line's last pallet, so its slot gets what really arrived.
pub async fn check(receipt_id: i64) -> laravel::Result<u32> {
    let code = code_of(receipt_id).await?;
    let short = db::transaction(async |_| {
        db::query!("UPDATE receipt_lines SET counted = planned, updated_at = now() WHERE receipt_id = {receipt_id}")
            .update()
            .await?;
        if receipt_id % 3 != 0 {
            return Ok(None);
        }

        // The line's last pallet keeps at least one unit, so it still makes its trip.
        let shortage: Option<(i64, i64, i32, String)> = db::query!(
            "SELECT rp.id, rl.id, LEAST(1 + {receipt_id} % 2, rp.quantity - 1)::int, p.sku
             FROM receipt_pallets rp
             JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
             JOIN products p ON p.id = rl.product_id
             WHERE rp.receipt_id = {receipt_id} AND rp.quantity > 1
             ORDER BY rl.id, rp.number DESC LIMIT 1"
        )
        .select_one_as()
        .await?;
        let Some((pallet, line, units, sku)) = shortage else {
            return Ok(None);
        };
        db::query!("UPDATE receipt_pallets SET quantity = quantity - {units}, updated_at = now() WHERE id = {pallet}")
            .update()
            .await?;
        db::query!("UPDATE receipt_lines SET counted = counted - {units}, updated_at = now() WHERE id = {line}")
            .update()
            .await?;
        let note = serde_json::to_string(
            &Text::key("receipt.note.short")
                .with("units", units)
                .with("sku", sku.clone()),
        )?;
        db::query!("UPDATE receipts SET note = CAST({note} AS jsonb), updated_at = now() WHERE id = {receipt_id}")
            .update()
            .await?;

        Ok(Some((units, sku)))
    })
    .await?;

    let message = match &short {
        Some((units, sku)) => Text::key("activity.receipt_short")
            .with("receipt", code.clone())
            .with("units", *units)
            .with("sku", sku.clone()),
        None => Text::key("activity.receipt_checked").with("receipt", code.clone()),
    };
    activity::record("receipt", message, Some(&code)).await?;

    Ok(short.map_or(0, |(units, _)| units as u32))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Putaway {
    pub forklift: String,
    pub mission: String,
    /// The pallets in the order the forklift sets them down.
    pub pallets: Vec<i64>,
}

/// Sends the forklift that can reach the staging area soonest to carry each pallet to its slot,
/// one trip per pallet, raising it to the slot's level. Notes when each pallet leaves the
/// staging area and when it lands.
pub async fn send_forklift(receipt_id: i64) -> laravel::Result<Putaway> {
    let (code, dock, _) = staging_of(receipt_id).await?;
    let staging = format!("{dock}-STG");
    let trips = receipts::putaway_trips(receipt_id).await?;
    let total = trips.len() as u32;

    let mut legs: Vec<Leg> = trips
        .iter()
        .flat_map(|trip| {
            [
                Leg::to(&staging)
                    .wait(
                        PICK_UP_S,
                        Text::key("stop.putaway_pickup")
                            .with("pallet", trip.number)
                            .with("pallets", total)
                            .with("receipt", code.clone()),
                    )
                    .picking_up(),
                Leg::to(&trip.node)
                    .wait(
                        LIFT_S + LIFT_PER_LEVEL_S * f64::from(trip.level - 1),
                        Text::key("stop.putaway")
                            .with("quantity", trip.quantity)
                            .with("product", trip.product.clone())
                            .with("location", trip.location.clone()),
                    )
                    .dropping_off(),
            ]
        })
        .collect();
    legs.push(Leg::to(format!("{dock}-X")));

    let node = routing::node(&staging)
        .await?
        .ok_or_else(|| DispatchError::NoStart(staging.clone()))?;
    let now = laravel::now().timestamp();
    let forklift = missions::soonest_free("forklift", [node.x, node.y], now)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor("forklift".into()))?;
    let start = forklift.free_at;
    let planned = missions::plan(&forklift.code, None, &legs, start).await?;
    let mission = missions::schedule(
        &planned,
        "receipt",
        &Text::key("mission.putaway").with("receipt", code.clone()),
        start,
        None,
    )
    .await?;

    let forklift_code = &forklift.code;
    db::transaction(async |_| {
        link_missions(receipt_id, &[&mission]).await?;
        for (index, trip) in trips.iter().enumerate() {
            let taken_at = offset(start, planned.window(2 * index).1);
            let stored_at = offset(start, planned.window(2 * index + 1).1);
            db::query!(
                "UPDATE receipt_pallets SET taken_at = {taken_at}, stored_at = {stored_at}, updated_at = now()
                 WHERE id = {trip.id}"
            )
            .update()
            .await?;
        }
        db::query!(
            "UPDATE receipts SET status = 'putaway', updated_at = now(),
                    forklift_id = (SELECT id FROM vehicles WHERE code = {forklift_code})
             WHERE id = {receipt_id}"
        )
        .update()
        .await?;

        Ok(())
    })
    .await?;

    activity::record(
        "receipt",
        Text::key("activity.receipt_putaway")
            .with("receipt", code.clone())
            .with("forklift", forklift.code.clone())
            .with("pallets", total),
        Some(&code),
    )
    .await?;

    Ok(Putaway {
        forklift: forklift.code,
        mission,
        pallets: trips.iter().map(|trip| trip.id).collect(),
    })
}

/// When to look again for a pallet that hasn't landed yet: at its landing, or shortly while its
/// trip is paused. Nothing once it is in its slot.
pub async fn landing_at(pallet_id: i64) -> laravel::Result<Option<Timestamp>> {
    let now = laravel::now().timestamp();
    let Some(landing) = receipts::landing(pallet_id).await? else {
        return Ok(None);
    };

    Ok(match landing.stored_at {
        _ if landing.paused => Some(offset(now, 5.0)),
        Some(at) if at > now => Some(at),
        _ => None,
    })
}

/// The pallet is in its slot: its units join the slot's stock, and the ledger says where from.
pub async fn post_pallet(pallet_id: i64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let posted = db::query!(
            "UPDATE receipt_pallets SET posted_at = now(), updated_at = now()
             WHERE id = {pallet_id} AND posted_at IS NULL"
        )
        .update()
        .await?;
        if posted == 0 {
            return Ok(());
        }
        db::query!(
            "INSERT INTO stock (location_id, product_id, lot, expires_on, quantity, created_at, updated_at)
             SELECT rp.location_id, rl.product_id, rl.lot, rl.expires_on, rp.quantity, now(), now()
             FROM receipt_pallets rp JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
             WHERE rp.id = {pallet_id} AND rp.quantity > 0
             ON CONFLICT (location_id, product_id, lot)
             DO UPDATE SET quantity = stock.quantity + EXCLUDED.quantity, updated_at = now()"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO stock_movements (product_id, lot, from_location_id, to_location_id, quantity, reason, reference, created_at)
             SELECT rl.product_id, rl.lot, NULL, rp.location_id, rp.quantity, 'putaway', r.code, now()
             FROM receipt_pallets rp
             JOIN receipt_lines rl ON rl.id = rp.receipt_line_id
             JOIN receipts r ON r.id = rp.receipt_id
             WHERE rp.id = {pallet_id} AND rp.quantity > 0"
        )
        .insert()
        .await?;

        Ok(())
    })
    .await
}

/// Every pallet is in its slot.
pub async fn complete(receipt_id: i64) -> laravel::Result<()> {
    db::query!("UPDATE receipts SET status = 'stored', stored_at = now(), updated_at = now() WHERE id = {receipt_id}")
        .update()
        .await?;

    let (code, units, slots): (String, i64, i64) = db::query!(
        "SELECT r.code, COALESCE(SUM(rp.quantity), 0)::bigint, count(DISTINCT rp.location_id)
         FROM receipts r LEFT JOIN receipt_pallets rp ON rp.receipt_id = r.id
         WHERE r.id = {receipt_id} GROUP BY r.code"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    activity::record(
        "receipt",
        Text::key("activity.receipt_stored")
            .with("receipt", code.clone())
            .with("units", units as u32)
            .with("slots", slots as u32),
        Some(&code),
    )
    .await?;

    Ok(())
}

/// Ties missions to the receipt they work for, so pauses, cancellations and the board find them.
async fn link_missions(receipt_id: i64, codes: &[&str]) -> laravel::Result<()> {
    for &code in codes {
        db::query!("UPDATE missions SET receipt_id = {receipt_id}, updated_at = now() WHERE code = {code}")
            .update()
            .await?;
    }

    Ok(())
}

async fn staging_of(receipt_id: i64) -> laravel::Result<(String, String, u32)> {
    let (code, dock, pallets): (String, Option<String>, i64) = db::query!(
        "SELECT r.code, d.code, (SELECT count(*) FROM receipt_pallets p WHERE p.receipt_id = r.id)
         FROM receipts r LEFT JOIN docks d ON d.id = r.dock_id WHERE r.id = {receipt_id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    let dock = dock.ok_or_else(|| ReceiptError::NoDock(code.clone()))?;

    Ok((code, dock, pallets as u32))
}

async fn code_of(receipt_id: i64) -> laravel::Result<String> {
    Ok(db::query!("SELECT code FROM receipts WHERE id = {receipt_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default())
}

fn offset(at: Timestamp, seconds: f64) -> Timestamp {
    Timestamp::from_millisecond(at.as_millisecond() + (seconds * 1000.0).round() as i64).unwrap_or(at)
}
