//! The fleet's plans: every actor shown on the map with the mission it is running, if any.

use std::collections::HashMap;

use laravel::db;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::support::lang::Text;
use crate::support::motion::{Motion, Route};

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct MissionPlan {
    pub code: String,
    #[serde(skip)]
    pub vehicle_id: Option<i64>,
    #[serde(skip)]
    pub worker_id: Option<i64>,
    pub purpose: String,
    #[db(json)]
    pub label: Text,
    #[db(json)]
    pub route: Route,
    pub speed_mps: f64,
    pub started_at: Timestamp,
    pub paused_at: Option<Timestamp>,
    pub paused_ms: i64,
    pub cancelled_at: Option<Timestamp>,
}

impl MissionPlan {
    /// Mission time elapsed at `now`, frozen while paused or once cancelled.
    pub fn elapsed_s(&self, now: Timestamp) -> f64 {
        let frozen = [self.paused_at, self.cancelled_at].into_iter().flatten().min();
        let until = frozen.map_or(now, |at| at.min(now));

        (until.as_millisecond() - self.started_at.as_millisecond() - self.paused_ms) as f64 / 1000.0
    }

    pub fn motion_at(&self, now: Timestamp) -> Motion {
        self.route.state_at(self.speed_mps, self.elapsed_s(now))
    }

    /// When the mission's last stop is done and the actor is free again.
    pub fn ends_at(&self) -> Timestamp {
        let planned = self.started_at.as_millisecond()
            + self.paused_ms
            + (self.route.duration(self.speed_mps) * 1000.0).round() as i64;
        let end = self.cancelled_at.map_or(planned, |at| at.as_millisecond().min(planned));

        Timestamp::from_millisecond(end).unwrap_or(self.started_at)
    }

    /// The absolute time a mission-relative offset falls at, ignoring pauses still to come.
    pub fn at(&self, offset_s: f64) -> Timestamp {
        let ms = self.started_at.as_millisecond() + self.paused_ms + (offset_s * 1000.0).round() as i64;

        Timestamp::from_millisecond(ms).unwrap_or(self.started_at)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    #[serde(skip)]
    pub id: i64,
    #[serde(skip)]
    pub is_vehicle: bool,
    pub code: String,
    /// `truck`, `forklift` or `picker`.
    pub kind: String,
    pub name: String,
    pub detail: Option<String>,
    pub home_x: Option<f64>,
    pub home_y: Option<f64>,
    pub max_speed_mps: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorPlan {
    #[serde(flatten)]
    pub actor: Actor,
    pub mission: Option<MissionPlan>,
}

impl ActorPlan {
    /// Where the actor is at `now`: along its mission, or at home without one.
    pub fn position_at(&self, now: Timestamp) -> Option<(f64, f64)> {
        match &self.mission {
            Some(mission) => {
                let motion = mission.motion_at(now);
                Some((motion.x, motion.y))
            }
            None => self.actor.home_x.zip(self.actor.home_y),
        }
    }
}

/// Each actor with the latest mission that has already started; a scheduled one takes over at
/// its start time, which is why this runs on every fleet tick.
pub async fn fleet(now: Timestamp) -> laravel::Result<Vec<ActorPlan>> {
    let actors: Vec<Actor> = db::query!(
        "SELECT v.id, true AS is_vehicle, v.code, v.type AS kind, v.name,
                CASE WHEN v.plate IS NULL THEN NULL ELSE v.plate || ' · ' || v.carrier END AS detail,
                ST_X(n.geom) AS home_x, ST_Y(n.geom) AS home_y, v.max_speed_mps
         FROM vehicles v LEFT JOIN yard_nodes n ON n.id = v.home_node_id
         UNION ALL
         SELECT w.id, false, w.code, w.role, w.name, NULL, ST_X(n.geom), ST_Y(n.geom), 1.3
         FROM workers w LEFT JOIN yard_nodes n ON n.id = w.home_node_id
         WHERE w.role = 'picker'
         ORDER BY code"
    )
    .select_as()
    .await?;

    let missions: Vec<MissionPlan> = db::query!(
        "SELECT DISTINCT ON (vehicle_id, worker_id)
                code, vehicle_id, worker_id, purpose, label, route, speed_mps,
                started_at, paused_at, paused_ms, cancelled_at
         FROM missions
         WHERE started_at <= {now}
         ORDER BY vehicle_id, worker_id, started_at DESC"
    )
    .select_as()
    .await?;

    let mut by_actor: HashMap<(bool, i64), MissionPlan> = missions
        .into_iter()
        .filter_map(|mission| match (mission.vehicle_id, mission.worker_id) {
            (Some(id), _) => Some(((true, id), mission)),
            (None, Some(id)) => Some(((false, id), mission)),
            _ => None,
        })
        .collect();

    Ok(actors
        .into_iter()
        .map(|actor| {
            let mission = by_actor.remove(&(actor.is_vehicle, actor.id));
            ActorPlan { actor, mission }
        })
        .collect())
}

pub async fn actor(code: &str) -> laravel::Result<Option<ActorPlan>> {
    actor_at(code, laravel::now().timestamp()).await
}

/// The actor with the mission it will be running at `at`, scheduled ones included.
pub async fn actor_at(code: &str, at: Timestamp) -> laravel::Result<Option<ActorPlan>> {
    Ok(fleet(at).await?.into_iter().find(|plan| plan.actor.code == code))
}

pub async fn mission(code: &str) -> laravel::Result<Option<MissionPlan>> {
    db::query!(
        "SELECT code, vehicle_id, worker_id, purpose, label, route, speed_mps,
                started_at, paused_at, paused_ms, cancelled_at
         FROM missions WHERE code = {code}"
    )
    .select_one_as()
    .await
}

/// A mission and everything whose timing hangs on it, as `(id, started_at)`: the mission paired
/// with it at a dock, every later mission of the actors involved, and the later visits to the
/// same docks, followed transitively. Cancelled missions are left out.
pub async fn chain(code: &str) -> laravel::Result<Vec<(i64, Timestamp)>> {
    db::query!(
        "WITH RECURSIVE chain(id) AS (
             SELECT id FROM missions WHERE code = {code}
             UNION
             SELECT next.id FROM chain c
             JOIN missions m ON m.id = c.id
             CROSS JOIN LATERAL (
                 SELECT later.id FROM missions later
                 WHERE later.started_at > m.started_at
                   AND (later.vehicle_id = m.vehicle_id OR later.worker_id = m.worker_id)
                 UNION ALL
                 SELECT unnest(ARRAY[a.truck_mission_id, a.forklift_mission_id]) FROM dock_appointments a
                 WHERE a.truck_mission_id = m.id OR a.forklift_mission_id = m.id
                 UNION ALL
                 SELECT unnest(ARRAY[after.truck_mission_id, after.forklift_mission_id])
                 FROM dock_appointments a
                 JOIN dock_appointments after ON after.dock_id = a.dock_id AND after.starts_at > a.starts_at
                 WHERE a.truck_mission_id = m.id OR a.forklift_mission_id = m.id
             ) next
             WHERE next.id IS NOT NULL
         )
         SELECT m.id, m.started_at FROM chain JOIN missions m ON m.id = chain.id
         WHERE m.cancelled_at IS NULL
         ORDER BY m.started_at"
    )
    .select_as()
    .await
}

/// The first open order or receipt the chain works for, by code.
pub async fn chain_order(code: &str) -> laravel::Result<Option<String>> {
    for (id, _) in chain(code).await? {
        let order = db::query!(
            "SELECT o.code FROM missions m JOIN orders o ON o.id = m.order_id
             WHERE m.id = {id} AND o.status NOT IN ('shipped', 'cancelled')
             UNION ALL
             SELECT r.code FROM missions m JOIN receipts r ON r.id = m.receipt_id
             WHERE m.id = {id} AND r.status NOT IN ('stored', 'cancelled')
             LIMIT 1"
        )
        .scalar::<String>()
        .await?;
        if order.is_some() {
            return Ok(order);
        }
    }

    Ok(None)
}

/// Freezes the chain at `now`. Every mission in it shares that exact pause time, which is how
/// resuming finds them again.
pub async fn pause_chain(code: &str, now: Timestamp) -> laravel::Result<u64> {
    let chain = chain(code).await?;

    db::transaction(async |tx| {
        let mut count = 0;
        for (id, _) in &chain {
            count += db::query!(
                tx,
                "UPDATE missions SET paused_at = {now}, updated_at = now() WHERE id = {id} AND paused_at IS NULL"
            )
            .update()
            .await?;
        }

        Ok(count)
    })
    .await
}

/// Thaws every mission frozen at `paused_at`. One already under way adds the pause to its paused
/// time; one that hadn't started, its dock appointment, its order's picks and its receipt's pallets move later by it.
pub async fn resume_chain(paused_at: Timestamp, now: Timestamp) -> laravel::Result<u64> {
    let pause_ms = now.as_millisecond() - paused_at.as_millisecond();

    db::transaction(async |tx| {
        db::query!(
            tx,
            "UPDATE dock_appointments a
             SET starts_at = a.starts_at + make_interval(secs => {pause_ms} / 1000.0),
                 ends_at = a.ends_at + make_interval(secs => {pause_ms} / 1000.0), updated_at = now()
             WHERE EXISTS (SELECT 1 FROM missions m WHERE m.paused_at = {paused_at}
                           AND m.id IN (a.truck_mission_id, a.forklift_mission_id))"
        )
        .update()
        .await?;
        db::query!(
            tx,
            "UPDATE pick_tasks t SET picked_at = t.picked_at + make_interval(secs => {pause_ms} / 1000.0),
                    updated_at = now()
             WHERE t.picked_at > {paused_at}
               AND t.order_id IN (SELECT order_id FROM missions WHERE paused_at = {paused_at} AND worker_id IS NOT NULL)"
        )
        .update()
        .await?;
        // A receipt's pallets keep their place in the plan: every moment still ahead moves later.
        db::query!(
            tx,
            "UPDATE receipt_pallets SET
                 staged_at = CASE WHEN staged_at > {paused_at}
                                  THEN staged_at + make_interval(secs => {pause_ms} / 1000.0) ELSE staged_at END,
                 taken_at = CASE WHEN taken_at > {paused_at}
                                 THEN taken_at + make_interval(secs => {pause_ms} / 1000.0) ELSE taken_at END,
                 stored_at = CASE WHEN stored_at > {paused_at}
                                  THEN stored_at + make_interval(secs => {pause_ms} / 1000.0) ELSE stored_at END,
                 updated_at = now()
             WHERE receipt_id IN (SELECT receipt_id FROM missions WHERE paused_at = {paused_at})"
        )
        .update()
        .await?;
        db::query!(
            tx,
            "UPDATE missions SET
                 paused_ms = paused_ms + CASE WHEN started_at <= paused_at THEN {pause_ms} ELSE 0 END,
                 started_at = CASE WHEN started_at > paused_at
                                   THEN started_at + make_interval(secs => {pause_ms} / 1000.0)
                                   ELSE started_at END,
                 paused_at = NULL, updated_at = now()
             WHERE paused_at = {paused_at}"
        )
        .update()
        .await
    })
    .await
}

/// Ends the chain at `now`: missions under way stop where they are, later ones are dropped along
/// with their dock appointments.
pub async fn cancel_chain(code: &str, now: Timestamp) -> laravel::Result<u64> {
    let chain = chain(code).await?;

    db::transaction(async |tx| {
        let mut count = 0;
        for (id, started_at) in &chain {
            if *started_at > now {
                db::query!(
                    tx,
                    "DELETE FROM dock_appointments WHERE truck_mission_id = {id} OR forklift_mission_id = {id}"
                )
                .delete()
                .await?;
                count += db::query!(tx, "DELETE FROM missions WHERE id = {id}").delete().await?;
            } else {
                db::query!(
                    tx,
                    "UPDATE dock_appointments SET ends_at = LEAST(ends_at, {now}), updated_at = now()
                     WHERE truck_mission_id = {id} OR forklift_mission_id = {id}"
                )
                .update()
                .await?;
                count += db::query!(
                    tx,
                    "UPDATE missions SET cancelled_at = {now}, paused_at = NULL, updated_at = now() WHERE id = {id}"
                )
                .update()
                .await?;
            }
        }

        Ok(count)
    })
    .await
}

#[derive(Debug, Clone, PartialEq, db::FromRow)]
struct MissionRow {
    actor: String,
    kind: String,
    order_code: Option<String>,
    code: String,
    vehicle_id: Option<i64>,
    worker_id: Option<i64>,
    purpose: String,
    #[db(json)]
    label: Text,
    #[db(json)]
    route: Route,
    speed_mps: f64,
    started_at: Timestamp,
    paused_at: Option<Timestamp>,
    paused_ms: i64,
    cancelled_at: Option<Timestamp>,
}

/// One line of the control room's mission list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionSummary {
    pub code: String,
    pub actor: String,
    pub kind: String,
    pub order: Option<String>,
    pub purpose: String,
    pub label: Text,
    pub stops: usize,
    pub started_at: Timestamp,
    pub ends_at: Timestamp,
    pub paused_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
}

/// Missions under way or planned, and those that ended in the last half hour, latest first.
pub async fn recent(limit: i64) -> laravel::Result<Vec<MissionSummary>> {
    let rows: Vec<MissionRow> = db::query!(
        "SELECT COALESCE(v.code, w.code) AS actor, COALESCE(v.type, w.role) AS kind, o.code AS order_code,
                m.code, m.vehicle_id, m.worker_id, m.purpose, m.label, m.route, m.speed_mps,
                m.started_at, m.paused_at, m.paused_ms, m.cancelled_at
         FROM missions m
         LEFT JOIN vehicles v ON v.id = m.vehicle_id
         LEFT JOIN workers w ON w.id = m.worker_id
         LEFT JOIN orders o ON o.id = m.order_id
         WHERE m.started_at > now() - interval '30 minutes' OR m.paused_at IS NOT NULL
         ORDER BY m.started_at DESC LIMIT {limit}"
    )
    .select_as()
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let plan = MissionPlan {
                code: row.code,
                vehicle_id: row.vehicle_id,
                worker_id: row.worker_id,
                purpose: row.purpose,
                label: row.label,
                route: row.route,
                speed_mps: row.speed_mps,
                started_at: row.started_at,
                paused_at: row.paused_at,
                paused_ms: row.paused_ms,
                cancelled_at: row.cancelled_at,
            };
            MissionSummary {
                ends_at: plan.ends_at(),
                stops: plan.route.stops.len(),
                actor: row.actor,
                kind: row.kind,
                order: row.order_code,
                code: plan.code,
                purpose: plan.purpose,
                label: plan.label,
                started_at: plan.started_at,
                paused_at: plan.paused_at,
                cancelled_at: plan.cancelled_at,
            }
        })
        .collect())
}
