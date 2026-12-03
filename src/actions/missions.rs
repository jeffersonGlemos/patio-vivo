use laravel::db;
use laravel::time::Timestamp;

use crate::actions::activity;
use crate::models::Simulation;
use crate::repositories::missions::{self, ActorPlan, MissionPlan};
use crate::repositories::routing::{self, Network, Waypoint};
use crate::support::lang::{self, Text};
use crate::support::motion::{Load, Route, Stop};

/// One stretch of a mission: drive to a node, then optionally wait there.
#[derive(Debug, Clone)]
pub struct Leg {
    pub to: String,
    pub dwell_s: f64,
    pub label: Text,
    /// The final segment is driven in reverse, as a truck backs into a dock bay.
    pub reverse: bool,
    pub load: Option<Load>,
}

impl Leg {
    pub fn to(node: impl Into<String>) -> Self {
        Self {
            to: node.into(),
            dwell_s: 0.0,
            label: Text::default(),
            reverse: false,
            load: None,
        }
    }

    pub fn wait(mut self, seconds: f64, label: impl Into<Text>) -> Self {
        self.dwell_s = seconds;
        self.label = label.into();
        self
    }

    pub fn reversing(mut self) -> Self {
        self.reverse = true;
        self
    }

    pub fn picking_up(mut self) -> Self {
        self.load = Some(Load::PickUp);
        self
    }

    pub fn dropping_off(mut self) -> Self {
        self.load = Some(Load::DropOff);
        self
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    #[error("{}", lang::error("errors.unknown_actor", &[("actor", .0)]))]
    UnknownActor(String),
    #[error("{}", lang::error("errors.no_start", &[("actor", .0)]))]
    NoStart(String),
    #[error("{}", lang::error("errors.no_route", &[("from", from), ("to", to)]))]
    NoRoute { from: String, to: String },
    #[error("{}", lang::error("errors.unknown_mission", &[("mission", .0)]))]
    UnknownMission(String),
    #[error("{}", lang::error("errors.mission_not_running", &[("mission", .0)]))]
    NotRunning(String),
    #[error("{}", lang::error("errors.mission_not_paused", &[("mission", .0)]))]
    NotPaused(String),
    #[error("{}", lang::error("errors.actor_paused", &[("actor", .0)]))]
    ActorPaused(String),
    #[error("{}", lang::error("errors.mission_serves_order", &[("mission", mission), ("order", order)]))]
    ServesOrder { mission: String, order: String },
}

/// A route worked out for an actor, not yet stored.
#[derive(Debug, Clone)]
pub struct Planned {
    pub actor: ActorPlan,
    pub route: Route,
    /// The actor's top speed at the simulation's pace.
    pub speed: f64,
}

impl Planned {
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Seconds from the mission's start until it reaches stop `index`, and until it leaves it.
    pub fn window(&self, index: usize) -> (f64, f64) {
        self.route.stop_window(self.speed(), index).unwrap_or_default()
    }

    pub fn duration(&self) -> f64 {
        self.route.duration(self.speed())
    }
}

/// Plans a mission over the yard network and starts it now. The actor leaves from where it is
/// (or from `from`), and any mission it was running is cut short at this moment.
pub async fn dispatch(
    code: &str,
    from: Option<&str>,
    legs: &[Leg],
    purpose: &str,
    label: impl Into<Text>,
) -> laravel::Result<String> {
    let now = laravel::now().timestamp();
    let planned = plan(code, from, legs, now).await?;

    schedule(&planned, purpose, &label.into(), now, None).await
}

/// Works out the route an actor would drive if it set off at `at`, from wherever its plans put
/// it by then.
pub async fn plan(code: &str, from: Option<&str>, legs: &[Leg], at: Timestamp) -> laravel::Result<Planned> {
    let actor = missions::actor_at(code, at)
        .await?
        .ok_or_else(|| DispatchError::UnknownActor(code.into()))?;
    let network = network_for(&actor);
    // The pace speeds up only what is planned from now on; running missions keep their timing.
    let pace = Simulation::current().await?.pace.clamp(0.25, 8.0);

    let (mut path, mut node) = starting_point(&actor, network, from, at).await?;
    let mut stops = Vec::new();
    let mut reversed = Vec::new();

    for leg in legs {
        let steps = routing::shortest_path(network, &node, &leg.to).await?;
        if steps.is_empty() {
            return Err(DispatchError::NoRoute {
                from: node,
                to: leg.to.clone(),
            }
            .into());
        }

        for point in points(&steps) {
            if path.last() != Some(&point) {
                path.push(point);
            }
        }
        let length = route_length(&path);

        if leg.reverse && path.len() >= 2 {
            let last_segment = route_length(&path[path.len() - 2..]);
            reversed.push([length - last_segment, length]);
        }
        if leg.dwell_s > 0.0 {
            stops.push(Stop {
                distance: length,
                dwell_s: leg.dwell_s / pace,
                label: leg.label.clone(),
                node: Some(leg.to.clone()),
                load: leg.load,
            });
        }
        node = leg.to.clone();
    }

    let speed = actor.actor.max_speed_mps * pace;

    Ok(Planned {
        actor,
        route: Route { path, stops, reversed },
        speed,
    })
}

fn network_for(plan: &ActorPlan) -> Network {
    match plan.actor.kind.as_str() {
        "truck" => Network::Road,
        "forklift" => Network::Forklift,
        _ => Network::Foot,
    }
}

/// The path starts at the actor's live position, then joins the network at its nearest node.
async fn starting_point(
    plan: &ActorPlan,
    network: Network,
    from: Option<&str>,
    now: Timestamp,
) -> laravel::Result<(Vec<[f64; 2]>, String)> {
    if let Some(from) = from {
        let node = routing::node(from)
            .await?
            .ok_or_else(|| DispatchError::NoStart(from.into()))?;
        return Ok((vec![[node.x, node.y]], node.code));
    }

    let (x, y) = plan
        .position_at(now)
        .ok_or_else(|| DispatchError::NoStart(plan.actor.code.clone()))?;
    let node = routing::nearest_node(network, x, y)
        .await?
        .ok_or_else(|| DispatchError::NoStart(plan.actor.code.clone()))?;

    Ok((vec![[x, y]], node.code))
}

/// Stores a planned mission to start at `starts_at`. Whatever the actor had planned from then on
/// gives way: a running mission stops there, and missions scheduled later are dropped.
pub async fn schedule(
    planned: &Planned,
    purpose: &str,
    label: &Text,
    starts_at: Timestamp,
    order_id: Option<i64>,
) -> laravel::Result<String> {
    let plan = &planned.actor;
    let route = &planned.route;
    let (vehicle_id, worker_id) = if plan.actor.is_vehicle {
        (Some(plan.actor.id), None)
    } else {
        (None, Some(plan.actor.id))
    };
    let route_json = serde_json::to_string(route)?;
    let label_json = serde_json::to_string(label)?;
    let wkt = linestring(&route.path);
    let length = route.length();
    let speed = planned.speed;

    db::transaction(async |tx| {
        db::query!(
            tx,
            "DELETE FROM missions WHERE started_at >= {starts_at}
             AND (vehicle_id = {vehicle_id} OR worker_id = {worker_id})"
        )
        .delete()
        .await?;
        db::query!(
            tx,
            "UPDATE missions SET cancelled_at = {starts_at}, updated_at = now()
             WHERE (cancelled_at IS NULL OR cancelled_at > {starts_at}) AND started_at < {starts_at}
             AND (vehicle_id = {vehicle_id} OR worker_id = {worker_id})"
        )
        .update()
        .await?;

        let id = db::query!(
            tx,
            "INSERT INTO missions (code, vehicle_id, worker_id, order_id, purpose, label, route, length_m,
                                   speed_mps, started_at, geom, created_at, updated_at)
             VALUES (md5(random()::text), {vehicle_id}, {worker_id}, {order_id}, {purpose}, CAST({label_json} AS jsonb),
                     CAST({route_json} AS jsonb), {length}, {speed}, {starts_at}, ST_GeomFromText({wkt}), now(), now())
             RETURNING id"
        )
        .insert_returning_id()
        .await?
        .unwrap_or_default();

        let code = format!("MIS-{id:05}");
        db::query!(tx, "UPDATE missions SET code = {code} WHERE id = {id}")
            .update()
            .await?;

        Ok(code)
    })
    .await
}

fn points(steps: &[Waypoint]) -> Vec<[f64; 2]> {
    steps.iter().map(|step| [step.x, step.y]).collect()
}

fn route_length(path: &[[f64; 2]]) -> f64 {
    Route {
        path: path.to_vec(),
        stops: vec![],
        reversed: vec![],
    }
    .length()
}

fn linestring(path: &[[f64; 2]]) -> String {
    let mut points: Vec<String> = path.iter().map(|[x, y]| format!("{x} {y}")).collect();
    if points.len() == 1 {
        points.push(points[0].clone());
    }

    format!("LINESTRING({})", points.join(", "))
}

/// Background work from `missions:demo` that real work may cut short.
pub const FILLER: [&str; 3] = ["pick", "haul", "park"];

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub code: String,
    /// When it can set off: now, or once its planned work is done.
    pub free_at: Timestamp,
    /// Whether the plans place it anywhere; an actor never dispatched has no position yet.
    pub located: bool,
}

/// The actor of `kind` that can reach `near` soonest, counting the work already planned for it.
pub async fn soonest_free(kind: &str, near: [f64; 2], not_before: Timestamp) -> laravel::Result<Option<Candidate>> {
    let plans = missions::fleet(horizon(not_before)).await?;

    Ok(plans
        .iter()
        // An actor in a paused chain of work can't take more until it is resumed.
        .filter(|plan| plan.actor.kind == kind && !plan.mission.as_ref().is_some_and(|m| m.paused_at.is_some()))
        .map(|plan| {
            let (free_at, position) = free(plan, not_before);
            let travel_ms = position.map_or(0, |[x, y]| {
                ((x - near[0]).hypot(y - near[1]) / plan.actor.max_speed_mps * 1000.0) as i64
            });
            let candidate = Candidate {
                code: plan.actor.code.clone(),
                free_at,
                located: position.is_some(),
            };
            (free_at.as_millisecond() + travel_ms, candidate)
        })
        .min_by_key(|(reach, _)| *reach)
        .map(|(_, candidate)| candidate))
}

/// When this actor's planned work is done, never before `not_before`.
pub async fn free_at(code: &str, not_before: Timestamp) -> laravel::Result<Timestamp> {
    let plan = missions::actor_at(code, horizon(not_before))
        .await?
        .ok_or_else(|| DispatchError::UnknownActor(code.into()))?;

    Ok(free(&plan, not_before).0)
}

/// Far enough ahead to see every mission already scheduled.
fn horizon(from: Timestamp) -> Timestamp {
    Timestamp::from_millisecond(from.as_millisecond() + 86_400_000).unwrap_or(from)
}

fn free(plan: &ActorPlan, not_before: Timestamp) -> (Timestamp, Option<[f64; 2]>) {
    match &plan.mission {
        Some(mission) if !FILLER.contains(&mission.purpose.as_str()) => {
            let end = mission.ends_at().max(not_before);
            let motion = mission.motion_at(end);
            (end, Some([motion.x, motion.y]))
        }
        _ => (not_before, plan.position_at(not_before).map(|(x, y)| [x, y])),
    }
}

/// Sends an actor to a node, to wait there, once the work already planned for it is done.
pub async fn start(code: &str, to: &str, dwell_s: f64) -> laravel::Result<String> {
    let now = laravel::now().timestamp();
    let at = free_at(code, now).await?;
    if paused(code).await? {
        return Err(DispatchError::ActorPaused(code.into()).into());
    }
    let label = Text::key("mission.manual_to").with("target", to);
    let leg = Leg::to(to).wait(dwell_s.max(1.0), Text::key("stop.manual"));
    let planned = plan(code, None, &[leg], at).await?;
    let mission = schedule(&planned, "manual", &label, at, None).await?;

    activity::record(
        "mission",
        Text::key("activity.mission_started")
            .with("actor", code)
            .with("target", to)
            .with("mission", mission.clone()),
        Some(&mission),
    )
    .await?;

    Ok(mission)
}

/// Whether the actor's work is on hold.
pub async fn paused(code: &str) -> laravel::Result<bool> {
    Ok(missions::actor_at(code, horizon(laravel::now().timestamp()))
        .await?
        .is_some_and(|plan| plan.mission.is_some_and(|mission| mission.paused_at.is_some())))
}

/// Freezes a mission with everything that depends on it: the mission paired with it at a dock,
/// what its actors do next, and later visits to the same docks. Returns how many froze.
pub async fn pause(code: &str) -> laravel::Result<u64> {
    let mission = running(code).await?;
    let now = laravel::now().timestamp();
    let count = missions::pause_chain(&mission.code, now).await?;

    activity::record(
        "mission",
        Text::key("activity.mission_paused")
            .with("mission", code)
            .with("count", count as u32),
        Some(code),
    )
    .await?;

    Ok(count)
}

/// Lets a paused chain go on from where it froze, shifting everything after it by the pause.
pub async fn resume(code: &str) -> laravel::Result<u64> {
    let mission = missions::mission(code)
        .await?
        .ok_or_else(|| DispatchError::UnknownMission(code.into()))?;
    let paused_at = mission.paused_at.ok_or_else(|| DispatchError::NotPaused(code.into()))?;
    let count = missions::resume_chain(paused_at, laravel::now().timestamp()).await?;

    activity::record(
        "mission",
        Text::key("activity.mission_resumed").with("mission", code),
        Some(code),
    )
    .await?;

    Ok(count)
}

/// Stops a mission where its actor stands, with the chain that depends on it: running missions end
/// now and the ones not started yet are dropped. Work that serves an order can't be cancelled.
pub async fn cancel(code: &str) -> laravel::Result<u64> {
    let mission = running(code).await?;
    if let Some(order) = missions::chain_order(&mission.code).await? {
        return Err(DispatchError::ServesOrder {
            mission: code.into(),
            order,
        }
        .into());
    }
    let count = missions::cancel_chain(&mission.code, laravel::now().timestamp()).await?;

    activity::record(
        "mission",
        Text::key("activity.mission_cancelled")
            .with("mission", code)
            .with("count", count as u32),
        Some(code),
    )
    .await?;

    Ok(count)
}

/// When a mission will be done, while it still has work left; `None` once it is over. A paused
/// mission has no end yet, so the caller is asked to look again shortly.
pub async fn finishing_at(code: String) -> laravel::Result<Option<Timestamp>> {
    let now = laravel::now().timestamp();
    let Some(mission) = missions::mission(&code).await? else {
        return Ok(None);
    };
    if mission.paused_at.is_some() {
        return Ok(Some(
            Timestamp::from_millisecond(now.as_millisecond() + 5_000).unwrap_or(now),
        ));
    }

    Ok((mission.ends_at() > now).then(|| mission.ends_at()))
}

async fn running(code: &str) -> laravel::Result<MissionPlan> {
    let mission = missions::mission(code)
        .await?
        .ok_or_else(|| DispatchError::UnknownMission(code.into()))?;
    let now = laravel::now().timestamp();
    if mission.paused_at.is_some() || mission.cancelled_at.is_some() || mission.ends_at() <= now {
        return Err(DispatchError::NotRunning(code.into()).into());
    }

    Ok(mission)
}
