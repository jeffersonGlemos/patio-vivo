//! A truck's visit to a dock. Loading and unloading happen at the bay and nowhere else: the truck
//! backs into its dock's bay, a forklift works that dock's door only while the truck is there, and
//! the truck stays exactly as long as the pallets take. Each visit books the dock, so the next
//! truck waits for the bay to clear.

use laravel::db;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::actions::activity;
use crate::actions::missions::{self, DispatchError, Leg, Planned};
use crate::repositories::{missions as plans, orders, routing};
use crate::support::lang::Text;

/// Seconds a truck needs at the bay before the first pallet moves, and after the last one.
const OPEN_DOORS_S: f64 = 20.0;
const CLOSE_DOORS_S: f64 = 25.0;
const PICK_UP_S: f64 = 20.0;
const SET_DOWN_S: f64 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Loading,
    Unloading,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Operation::Loading => "loading",
            Operation::Unloading => "unloading",
        }
    }
}

/// What to book: which truck at which dock, and the pallets moving between the truck and `yard`
/// (where loads are picked up from, or set down at).
#[derive(Debug, Clone)]
pub struct VisitRequest<'a> {
    pub truck: &'a str,
    pub dock: &'a str,
    pub operation: Operation,
    pub pallets: u32,
    pub yard: &'a str,
    /// Where the truck enters from; its current position when `None`.
    pub from: Option<&'a str>,
    pub exit: &'a str,
    /// What the pallets are, as the labels show it: an order code or a cargo description.
    pub cargo: Text,
    pub purpose: &'a str,
    pub order_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub truck_mission: String,
    pub forklift: String,
    pub forklift_mission: String,
    pub arrives_at: Timestamp,
    pub departs_at: Timestamp,
    /// When each pallet leaves the yard spot for the truck, or is set down there off it.
    #[serde(default)]
    pub pallets_at: Vec<Timestamp>,
}

pub async fn book(request: VisitRequest<'_>) -> laravel::Result<Visit> {
    let now = laravel::now().timestamp();
    let bay = format!("{}-BAY", request.dock);
    let door = format!("{}-DOOR", request.dock);
    let number = request.dock.trim_start_matches("D-");
    let pallets = request.pallets.max(1);

    let truck_free = missions::free_at(request.truck, now).await?;
    let dock_free = orders::dock_free_at(request.dock).await?.unwrap_or(now);

    let (truck_stop, mission, forklift_mission) = match request.operation {
        Operation::Loading => ("stop.truck_loading", "mission.dock_loading", "stop.forklift_loading"),
        Operation::Unloading => (
            "stop.truck_unloading",
            "mission.dock_unloading",
            "stop.forklift_unloading",
        ),
    };
    let truck_legs = |dwell: f64| {
        [
            Leg::to(&bay)
                .wait(
                    dwell,
                    Text::key(truck_stop)
                        .with("cargo", request.cargo.clone())
                        .with("dock", number),
                )
                .reversing(),
            Leg::to(request.exit),
        ]
    };

    // The truck sets off as soon as it is free, unless that would put it at a bay still taken.
    let mut truck_start = truck_free;
    let mut truck = missions::plan(request.truck, request.from, &truck_legs(1.0), truck_start).await?;
    let docking = truck.window(0).0;
    if offset(truck_start, docking) < dock_free {
        truck_start = offset(dock_free, -docking);
        truck = missions::plan(request.truck, request.from, &truck_legs(1.0), truck_start).await?;
    }
    let arrives_at = offset(truck_start, truck.window(0).0);

    let door_node = routing::node(&door)
        .await?
        .ok_or_else(|| DispatchError::NoStart(door.clone()))?;
    let forklift = missions::soonest_free("forklift", [door_node.x, door_node.y], now)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor("forklift".into()))?;

    let forklift_legs = forklift_legs(&request, &door, pallets, number);
    let first_door = match request.operation {
        Operation::Loading => 1,
        Operation::Unloading => 0,
    };
    let last_door = match request.operation {
        Operation::Loading => 2 * pallets as usize - 1,
        Operation::Unloading => 2 * pallets as usize - 2,
    };

    // The forklift reaches the door only once the truck is backed in with its doors open.
    let mut forklift_start = forklift.free_at.max(now);
    let mut planned = missions::plan(&forklift.code, None, &forklift_legs, forklift_start).await?;
    let ready = offset(arrives_at, OPEN_DOORS_S);
    let reach_door = offset(forklift_start, planned.window(first_door).0);
    if reach_door < ready {
        forklift_start = offset(forklift_start, seconds_between(reach_door, ready));
        planned = missions::plan(&forklift.code, None, &forklift_legs, forklift_start).await?;
    }
    let last_pallet = offset(forklift_start, planned.window(last_door).1);
    let at_yard = match request.operation {
        Operation::Loading => 0,
        Operation::Unloading => 1,
    };
    let pallets_at = (0..pallets as usize)
        .map(|pallet| offset(forklift_start, planned.window(2 * pallet + at_yard).1))
        .collect();

    let dwell = seconds_between(arrives_at, last_pallet) + CLOSE_DOORS_S;
    set_dwell(&mut truck, dwell);
    let departs_at = offset(arrives_at, dwell);

    let label = Text::key(mission).with("dock", number);
    let truck_mission = missions::schedule(&truck, request.purpose, &label, truck_start, request.order_id).await?;
    let forklift_mission = missions::schedule(
        &planned,
        request.purpose,
        &Text::key(forklift_mission)
            .with("truck", request.truck)
            .with("dock", number),
        forklift_start,
        request.order_id,
    )
    .await?;

    let (dock, truck_code, order_id, operation) = (
        request.dock,
        request.truck,
        request.order_id,
        request.operation.as_str(),
    );
    db::query!(
        "INSERT INTO dock_appointments (dock_id, vehicle_id, order_id, operation, starts_at, ends_at,
                                        truck_mission_id, forklift_mission_id, created_at, updated_at)
         SELECT d.id, v.id, {order_id}, {operation}, {arrives_at}, {departs_at},
                (SELECT id FROM missions WHERE code = {truck_mission}),
                (SELECT id FROM missions WHERE code = {forklift_mission}), now(), now()
         FROM docks d, vehicles v WHERE d.code = {dock} AND v.code = {truck_code}"
    )
    .insert()
    .await?;

    Ok(Visit {
        truck_mission,
        forklift: forklift.code,
        forklift_mission,
        arrives_at,
        departs_at,
        pallets_at,
    })
}

/// Cargo a dispatched truck may carry, by translation key.
pub const CARGO: [&str; 8] = [
    "cargo.dry_goods",
    "cargo.returns",
    "cargo.supplies",
    "cargo.orders",
    "cargo.electronics",
    "cargo.packaging",
    "cargo.beverages",
    "cargo.chilled",
];

/// Sends a chosen truck to a dock with pallets of some cargo, from the control room. It sets off
/// once its planned work is done and the bay is clear, and drives off to the highway after.
pub async fn dispatch(
    truck: &str,
    dock: &str,
    operation: Operation,
    pallets: u32,
    cargo: &str,
) -> laravel::Result<Visit> {
    if missions::paused(truck).await? {
        return Err(DispatchError::ActorPaused(truck.into()).into());
    }
    let located = plans::actor(truck)
        .await?
        .is_some_and(|plan| plan.position_at(laravel::now().timestamp()).is_some());

    let visit = book(VisitRequest {
        truck,
        dock,
        operation,
        pallets,
        yard: &format!("{dock}-STG"),
        from: (!located).then_some("HW-W"),
        exit: "HW-E",
        cargo: Text::key(cargo),
        purpose: "dock",
        order_id: None,
    })
    .await?;

    activity::record(
        "dock",
        Text::key("activity.truck_dispatched")
            .with("truck", truck)
            .with("dock", dock.trim_start_matches("D-"))
            .with("operation", Text::key(format!("dock.operation.{}", operation.as_str())))
            .with("pallets", pallets)
            .with("cargo", Text::key(cargo))
            .with("forklift", visit.forklift.clone()),
        Some(&visit.truck_mission),
    )
    .await?;

    Ok(visit)
}

/// One trip per pallet between the yard spot and the truck's door, then park beside the dock.
fn forklift_legs(request: &VisitRequest<'_>, door: &str, pallets: u32, number: &str) -> Vec<Leg> {
    let truck = request.truck;
    let cargo = &request.cargo;
    let trip = |key: &str, pallet: u32| {
        Text::key(key)
            .with("pallet", pallet)
            .with("pallets", pallets)
            .with("cargo", cargo.clone())
    };
    let at_door = |key: &str| Text::key(key).with("truck", truck).with("dock", number);
    let mut legs: Vec<Leg> = (1..=pallets)
        .flat_map(|pallet| match request.operation {
            Operation::Loading => [
                Leg::to(request.yard)
                    .wait(PICK_UP_S, trip("stop.pallet_pickup", pallet))
                    .picking_up(),
                Leg::to(door)
                    .wait(SET_DOWN_S, at_door("stop.forklift_loading"))
                    .dropping_off(),
            ],
            Operation::Unloading => [
                Leg::to(door)
                    .wait(PICK_UP_S, at_door("stop.forklift_unloading"))
                    .picking_up(),
                Leg::to(request.yard)
                    .wait(SET_DOWN_S, trip("stop.pallet_check", pallet))
                    .dropping_off(),
            ],
        })
        .collect();
    legs.push(Leg::to(format!("{}-X", request.dock)));

    legs
}

fn set_dwell(planned: &mut Planned, dwell: f64) {
    if let Some(stop) = planned.route.stops.first_mut() {
        stop.dwell_s = dwell;
    }
}

fn offset(at: Timestamp, seconds: f64) -> Timestamp {
    Timestamp::from_millisecond(at.as_millisecond() + (seconds * 1000.0).round() as i64).unwrap_or(at)
}

fn seconds_between(from: Timestamp, to: Timestamp) -> f64 {
    (to.as_millisecond() - from.as_millisecond()) as f64 / 1000.0
}
