//! An order's way through the warehouse. Each function is one step of `FulfillOrder`: it records
//! what happened and moves the order to its next status, so every screen reads progress from the
//! order itself.

use laravel::db;
use laravel::time::Timestamp;
use laravel::workflow::{self, Resumed, Token};
use serde::{Deserialize, Serialize};

use crate::actions::activity;
use crate::actions::dock_operations::{self, Operation, VisitRequest};
use crate::actions::missions::{self, DispatchError, Leg};
use crate::models::Simulation;
use crate::repositories::{orders, routing};
use crate::support::lang::{self, Text};
use crate::support::packing::{self, Item};

/// Seconds at a slot: reaching in, plus a little per unit taken.
const PICK_S: f64 = 10.0;
const PICK_PER_UNIT_S: f64 = 1.5;
const PACK_S: f64 = 25.0;
const PACK_PER_BOX_S: f64 = 6.0;

#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    #[error("{}", lang::error("errors.no_stock", &[("warehouse", .0)]))]
    NoStock(String),
    #[error("{}", lang::error("errors.unknown_sku", &[("sku", .0)]))]
    UnknownSku(String),
    #[error("{}", lang::error("errors.unknown_warehouse", &[("warehouse", .0)]))]
    UnknownWarehouse(String),
    #[error("{}", lang::error("errors.no_dock", &[("order", &.0.to_string())]))]
    NoDock(i64),
    #[error("{}", lang::error("errors.not_awaiting_release", &[("order", .0)]))]
    NotAwaitingRelease(String),
}

/// Records a new order; it waits for `FulfillOrder` to reserve its stock.
pub async fn create(warehouse: &str, customer: &str, city: &str, lines: &[(String, i32)]) -> laravel::Result<i64> {
    let warehouse_id = db::query!("SELECT id FROM warehouses WHERE code = {warehouse}")
        .scalar::<i64>()
        .await?
        .ok_or_else(|| OrderError::UnknownWarehouse(warehouse.into()))?;

    let (id, code) = db::transaction(async |tx| {
        let id = db::query!(
            tx,
            "INSERT INTO orders (code, customer, city, warehouse_id, status, created_at, updated_at)
             VALUES (md5(random()::text), {customer}, {city}, {warehouse_id}, 'received', now(), now())
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .unwrap_or_default();
        let code = format!("PED-{id:05}");
        db::query!(tx, "UPDATE orders SET code = {code} WHERE id = {id}")
            .update()
            .await?;

        for (sku, quantity) in lines {
            let product = db::query!(tx, "SELECT id FROM products WHERE sku = {sku}")
                .scalar::<i64>()
                .await?
                .ok_or_else(|| OrderError::UnknownSku(sku.clone()))?;
            db::query!(
                tx,
                "INSERT INTO order_lines (order_id, product_id, quantity, created_at, updated_at)
                 VALUES ({id}, {product}, {quantity}, now(), now())"
            )
            .insert()
            .await?;
        }

        Ok((id, code))
    })
    .await?;

    activity::record(
        "order",
        Text::key("activity.order_received")
            .with("order", code.clone())
            .with("warehouse", Text::key(format!("warehouse.name.{warehouse}"))),
        Some(&code),
    )
    .await?;

    Ok(id)
}

/// An order for a few products the warehouse has on hand, for a made-up customer.
pub async fn random(warehouse: &str) -> laravel::Result<i64> {
    let available = orders::available(warehouse).await?;
    if available.is_empty() {
        return Err(OrderError::NoStock(warehouse.into()).into());
    }

    // Drawn by the database so orders generated in the same instant still differ.
    let seed = db::query!("SELECT floor(random() * 1e9)::bigint")
        .scalar::<i64>()
        .await?
        .unwrap_or_default()
        .unsigned_abs() as usize;
    let count = 2 + seed % 3;
    let lines: Vec<(String, i32)> = (0..count.min(available.len()))
        .map(|index| {
            let product = &available[(seed / 7 + index * 13) % available.len()];
            let quantity = (1 + (seed / 11 + index * 5) % 8) as i64;
            (product.sku.clone(), quantity.min(product.available) as i32)
        })
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_iter()
        .collect();

    let customer = CUSTOMERS[seed % CUSTOMERS.len()];
    let city = CITIES[(seed / 3) % CITIES.len()];

    create(warehouse, customer, city, &lines).await
}

const CUSTOMERS: [&str; 8] = [
    "Mercado Bom Preço",
    "Farmácia Vida",
    "Empório Serra Azul",
    "Atacadão do Vale",
    "Pet Shop Amigo Fiel",
    "Supermercado Ipê",
    "Distribuidora Litoral",
    "Loja Casa & Cia",
];

const CITIES: [&str; 6] = [
    "Campinas",
    "Jundiaí",
    "Sorocaba",
    "Santos",
    "São José dos Campos",
    "Ribeirão Preto",
];

/// Reserves each line first-expiring first and lays out the pick walk in rack order. Lines that
/// can't be covered keep what they got; an order with nothing to pick is cancelled.
pub async fn reserve(order_id: i64) -> laravel::Result<usize> {
    let tasks = db::transaction(async |tx| {
        let lines: Vec<(i64, i64, i32, i64)> = db::query!(
            tx,
            "SELECT ol.id, ol.product_id, ol.quantity, o.warehouse_id
             FROM order_lines ol JOIN orders o ON o.id = ol.order_id
             WHERE ol.order_id = {order_id} ORDER BY ol.id"
        )
        .select_as()
        .await?;

        let mut tasks = Vec::new();
        for (line_id, product_id, quantity, warehouse_id) in lines {
            let mut missing = quantity;
            for allocation in orders::allocations(product_id, warehouse_id).await? {
                if missing == 0 {
                    break;
                }
                let take = missing.min(allocation.available);
                missing -= take;
                db::query!(
                    tx,
                    "UPDATE stock SET reserved = reserved + {take}, updated_at = now() WHERE id = {allocation.stock_id}"
                )
                .update()
                .await?;
                tasks.push((line_id, allocation, take));
            }
            let reserved = quantity - missing;
            db::query!(
                tx,
                "UPDATE order_lines SET reserved = {reserved}, updated_at = now() WHERE id = {line_id}"
            )
            .update()
            .await?;
        }

        // Aisle by aisle, up one side and back down the next, so the walk never doubles back.
        tasks.sort_by_key(|(_, allocation, _)| {
            let bay = if allocation.aisle % 2 == 0 { -allocation.bay } else { allocation.bay };
            (allocation.aisle, bay)
        });
        for (sequence, (line_id, allocation, quantity)) in tasks.iter().enumerate() {
            let sequence = sequence as i32;
            db::query!(
                tx,
                "INSERT INTO pick_tasks (order_id, order_line_id, stock_id, location_id, quantity, sequence, created_at, updated_at)
                 VALUES ({order_id}, {line_id}, {allocation.stock_id}, {allocation.location_id}, {quantity}, {sequence}, now(), now())"
            )
            .insert()
            .await?;
        }

        let (status, note) = if tasks.is_empty() {
            ("cancelled", Some("order.note.no_stock"))
        } else {
            ("reserved", None)
        };
        db::query!(
            tx,
            "UPDATE orders SET status = {status}, note = {note}, updated_at = now() WHERE id = {order_id}"
        )
        .update()
        .await?;

        Ok(tasks.len())
    })
    .await?;

    let code = code_of(order_id).await?;
    let message = if tasks == 0 {
        Text::key("activity.order_cancelled").with("order", code.clone())
    } else {
        Text::key("activity.order_reserved")
            .with("order", code.clone())
            .with("count", tasks as u32)
    };
    activity::record("order", message, Some(&code)).await?;

    Ok(tasks)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Picking {
    pub picker: String,
    pub mission: String,
    /// When the picker finishes packing at the station.
    pub done_at: Timestamp,
}

/// Sends the picker who can reach the packing station soonest along the pick walk, then to pack.
/// Each task is marked picked at the moment the plan has the picker leave its slot.
pub async fn send_picker(order_id: i64) -> laravel::Result<Picking> {
    let (code, warehouse): (String, String) = db::query!(
        "SELECT o.code, w.code FROM orders o JOIN warehouses w ON w.id = o.warehouse_id WHERE o.id = {order_id}"
    )
    .select_one_as()
    .await?
    .unwrap_or_default();
    let walk = orders::pick_walk(order_id).await?;
    let station = packing_station(&warehouse);

    // Consecutive tasks at the same slot become one stop.
    let mut stops: Vec<(String, f64, Text, Vec<i64>)> = Vec::new();
    for task in &walk {
        let dwell = PICK_PER_UNIT_S * task.quantity as f64;
        let label = Text::key("stop.picking")
            .with("quantity", task.quantity)
            .with("product", task.product.clone())
            .with("location", task.location.clone());
        match stops.last_mut() {
            Some(last) if last.0 == task.node => {
                last.1 += dwell;
                last.3.push(task.id);
            }
            _ => stops.push((task.node.clone(), PICK_S + dwell, label, vec![task.id])),
        }
    }
    let boxes = packing::pack(&items(order_id).await?).len() as f64;
    let mut legs: Vec<Leg> = stops
        .iter()
        .map(|(node, dwell, label, _)| Leg::to(node).wait(*dwell, label.clone()))
        .collect();
    legs.push(Leg::to(station).wait(
        PACK_S + PACK_PER_BOX_S * boxes,
        Text::key("stop.packing_order").with("order", code.clone()),
    ));

    let node = routing::node(station)
        .await?
        .ok_or_else(|| DispatchError::NoStart(station.into()))?;
    let now = laravel::now().timestamp();
    let picker = missions::soonest_free("picker", [node.x, node.y], now)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor("picker".into()))?;
    let planned = missions::plan(&picker.code, None, &legs, picker.free_at).await?;
    let mission = missions::schedule(
        &planned,
        "order",
        &Text::key("mission.picking_order").with("order", code.clone()),
        picker.free_at,
        Some(order_id),
    )
    .await?;

    for (index, (_, _, _, tasks)) in stops.iter().enumerate() {
        let picked_at = offset(picker.free_at, planned.window(index).1);
        for task in tasks {
            db::query!("UPDATE pick_tasks SET picked_at = {picked_at}, updated_at = now() WHERE id = {task}")
                .update()
                .await?;
        }
    }
    let picker_code = &picker.code;
    db::query!(
        "UPDATE orders SET status = 'picking', picker_id = (SELECT id FROM workers WHERE code = {picker_code}),
                updated_at = now()
         WHERE id = {order_id}"
    )
    .update()
    .await?;

    activity::record(
        "order",
        Text::key("activity.order_picking")
            .with("order", code.clone())
            .with("picker", picker.code.clone())
            .with("count", walk.len() as u32),
        Some(&code),
    )
    .await?;

    Ok(Picking {
        picker: picker.code,
        mission,
        done_at: offset(picker.free_at, planned.duration()),
    })
}

/// The picked units leave their slots: stock and reservations go down and each pick is logged.
pub async fn confirm_picks(order_id: i64) -> laravel::Result<()> {
    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE stock s SET quantity = s.quantity - t.quantity, reserved = s.reserved - t.quantity, updated_at = now()
             FROM pick_tasks t WHERE t.stock_id = s.id AND t.order_id = {order_id}"
        )
        .update()
        .await?;
        db::query!(
            tx,
            "INSERT INTO stock_movements (product_id, lot, from_location_id, to_location_id, quantity, reason, reference, created_at)
             SELECT s.product_id, s.lot, t.location_id, NULL, t.quantity, 'picking', o.code, now()
             FROM pick_tasks t JOIN stock s ON s.id = t.stock_id JOIN orders o ON o.id = t.order_id
             WHERE t.order_id = {order_id}"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "UPDATE order_lines ol SET picked = ol.reserved, updated_at = now() WHERE ol.order_id = {order_id}"
        )
        .update()
        .await?;

        Ok(())
    })
    .await
}

/// Boxes the order and works out the pallets the forklift will load.
pub async fn pack(order_id: i64) -> laravel::Result<u32> {
    let packages = packing::pack(&items(order_id).await?);
    let pallets = packing::pallets(&packages) as i32;
    let volume: f64 = packages.iter().map(|package| package.volume_m3).sum();
    let weight: f64 = packages.iter().map(|package| package.weight_kg).sum();

    let code = db::transaction(async |tx| {
        let code: String = db::query!(tx, "SELECT code FROM orders WHERE id = {order_id}")
            .scalar::<String>()
            .await?
            .unwrap_or_default();
        db::query!(tx, "DELETE FROM boxes WHERE order_id = {order_id}")
            .delete()
            .await?;
        for (index, package) in packages.iter().enumerate() {
            let box_code = format!("{code}-CX{:02}", index + 1);
            db::query!(
                tx,
                "INSERT INTO boxes (order_id, code, kind, volume_m3, fill_m3, weight_kg, created_at, updated_at)
                 VALUES ({order_id}, {box_code}, {package.kind}, {package.volume_m3}, {package.fill_m3},
                         {package.weight_kg}, now(), now())"
            )
            .insert()
            .await?;
        }
        db::query!(
            tx,
            "UPDATE orders SET status = 'packed', volume_m3 = {volume}, weight_kg = {weight}, pallets = {pallets},
                    updated_at = now()
             WHERE id = {order_id}"
        )
        .update()
        .await?;

        Ok(code)
    })
    .await?;

    activity::record(
        "order",
        Text::key("activity.order_packed")
            .with("order", code.clone())
            .with("boxes", packages.len() as u32)
            .with("pallets", pallets),
        Some(&code),
    )
    .await?;

    Ok(pallets as u32)
}

/// Books the dock that frees up first among the order's warehouse docks, with the truck that can
/// reach it soonest. Cold-room orders ship through the neighbouring warehouse's docks.
pub async fn book_dock(order_id: i64) -> laravel::Result<dock_operations::Visit> {
    let (code, pallets): (String, i32) = db::query!("SELECT code, pallets FROM orders WHERE id = {order_id}")
        .select_one_as()
        .await?
        .unwrap_or_default();
    let docks = orders::docks_for(order_id).await?;

    let now = laravel::now().timestamp();
    let mut dock = None;
    for candidate in docks {
        let free = orders::dock_free_at(&candidate).await?.unwrap_or(now).max(now);
        if dock.as_ref().is_none_or(|(_, at)| free < *at) {
            dock = Some((candidate, free));
        }
    }
    let (dock, _) = dock.ok_or(OrderError::NoDock(order_id))?;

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
        operation: Operation::Loading,
        pallets: pallets.max(1) as u32,
        yard: &format!("{dock}-STG"),
        // A truck the yard has never seen comes in off the highway.
        from: (!truck.located).then_some("HW-W"),
        exit: "HW-E",
        cargo: Text::from(code.clone()),
        purpose: "order",
        order_id: Some(order_id),
    })
    .await?;

    let forklift = &visit.forklift;
    let truck_code = &truck.code;
    db::query!(
        "UPDATE orders SET status = 'loading', updated_at = now(),
                truck_id = (SELECT id FROM vehicles WHERE code = {truck_code}),
                forklift_id = (SELECT id FROM vehicles WHERE code = {forklift}),
                dock_id = (SELECT id FROM docks WHERE code = {dock})
         WHERE id = {order_id}"
    )
    .update()
    .await?;

    activity::record(
        "order",
        Text::key("activity.order_loading")
            .with("order", code.clone())
            .with("truck", truck.code.clone())
            .with("dock", dock.trim_start_matches("D-"))
            .with("forklift", visit.forklift.clone()),
        Some(&code),
    )
    .await?;

    Ok(visit)
}

/// The truck has pulled away from the bay with the order aboard.
pub async fn ship(order_id: i64) -> laravel::Result<()> {
    db::transaction(async |tx| {
        db::query!(
            tx,
            "INSERT INTO shipments (order_id, vehicle_id, dock_id, departed_at, created_at, updated_at)
             SELECT id, truck_id, dock_id, now(), now(), now() FROM orders
             WHERE id = {order_id} AND truck_id IS NOT NULL AND dock_id IS NOT NULL
             ON CONFLICT (order_id) DO NOTHING"
        )
        .insert()
        .await?;
        db::query!(
            tx,
            "UPDATE orders SET status = 'shipped', shipped_at = now(), updated_at = now() WHERE id = {order_id}"
        )
        .update()
        .await?;

        Ok(())
    })
    .await?;

    let code = code_of(order_id).await?;
    activity::record(
        "order",
        Text::key("activity.order_shipped").with("order", code.clone()),
        Some(&code),
    )
    .await?;

    Ok(())
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Released;

/// What a held order's run waits on until someone releases it.
pub fn release_token(order_id: i64) -> Token<Released> {
    Token::new(format!("orders.{order_id}.release"))
}

/// Holds a packed order for a manual release when the simulation asks for it.
pub async fn hold(order_id: i64) -> laravel::Result<bool> {
    if !Simulation::current().await?.manual_release {
        return Ok(false);
    }
    db::query!("UPDATE orders SET awaiting_release = true, updated_at = now() WHERE id = {order_id}")
        .update()
        .await?;
    let code = code_of(order_id).await?;
    activity::record(
        "order",
        Text::key("activity.order_awaiting_release").with("order", code.clone()),
        Some(&code),
    )
    .await?;

    Ok(true)
}

/// Lets a held order go on to a dock.
pub async fn release(code: &str) -> laravel::Result<()> {
    let id = db::query!("SELECT id FROM orders WHERE code = {code} AND awaiting_release")
        .scalar::<i64>()
        .await?
        .ok_or_else(|| OrderError::NotAwaitingRelease(code.into()))?;

    match workflow::resume(release_token(id), Released).await? {
        Resumed::NotFound => Err(OrderError::NotAwaitingRelease(code.into()).into()),
        _ => Ok(()),
    }
}

/// The released order stops waiting; run as a step once the run resumes.
pub async fn released(order_id: i64) -> laravel::Result<()> {
    db::query!("UPDATE orders SET awaiting_release = false, updated_at = now() WHERE id = {order_id}")
        .update()
        .await?;
    let code = code_of(order_id).await?;
    activity::record(
        "order",
        Text::key("activity.order_released").with("order", code.clone()),
        Some(&code),
    )
    .await?;

    Ok(())
}

async fn code_of(order_id: i64) -> laravel::Result<String> {
    Ok(db::query!("SELECT code FROM orders WHERE id = {order_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_default())
}

async fn items(order_id: i64) -> laravel::Result<Vec<Item>> {
    Ok(orders::line_volumes(order_id)
        .await?
        .into_iter()
        .map(|line| Item {
            volume_m3: line.volume_m3,
            weight_kg: line.weight_kg,
            quantity: line.quantity.max(0) as u32,
        })
        .collect())
}

/// The cold room has no packing station; its orders are packed at its door.
fn packing_station(warehouse: &str) -> &'static str {
    match warehouse {
        "WH-A" => "A-PACK",
        "WH-B" => "B-PACK",
        _ => "C-DOOR",
    }
}

fn offset(at: Timestamp, seconds: f64) -> Timestamp {
    Timestamp::from_millisecond(at.as_millisecond() + (seconds * 1000.0).round() as i64).unwrap_or(at)
}
