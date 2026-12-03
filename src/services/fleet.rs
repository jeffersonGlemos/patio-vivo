//! The live fleet: every second it derives each actor's state from its mission plan and publishes
//! one frame that every stream shares, so the work doesn't grow with the number of viewers.

use std::sync::{Arc, RwLock};

use laravel::container::{Inject, singleton};
use laravel::time::Timestamp;
use serde::Serialize;
use tokio::sync::watch;

use crate::repositories::missions::{self, ActorPlan};
use crate::repositories::orders::{self, OrderCard};
use crate::repositories::receipts::{self, ReceiptCard};
use crate::services::telemetry::{SystemLoad, Telemetry};
use crate::support::motion::{Motion, Phase};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetPlans {
    pub revision: u64,
    pub actors: Vec<ActorPlan>,
    pub orders: Vec<OrderCard>,
    pub receipts: Vec<ReceiptCard>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetFrame {
    pub revision: u64,
    /// Epoch milliseconds; browsers derive their clock offset from it.
    pub server_time: i64,
    pub actors: Vec<ActorState>,
    pub system: SystemLoad,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorState {
    pub code: String,
    pub mission: Option<String>,
    #[serde(flatten)]
    pub motion: Motion,
}

pub struct Fleet {
    plans: RwLock<Arc<FleetPlans>>,
    frames: watch::Sender<Arc<FleetFrame>>,
}

#[singleton]
async fn fleet() -> laravel::Result<Fleet> {
    Ok(Fleet {
        plans: RwLock::default(),
        frames: watch::Sender::new(Arc::default()),
    })
}

/// Runs every second in the server process.
pub async fn tick(fleet: Inject<Fleet>, telemetry: Inject<Telemetry>) -> laravel::Result<()> {
    fleet.refresh(telemetry.sample()).await
}

impl Fleet {
    pub fn plans(&self) -> Arc<FleetPlans> {
        self.plans.read().map(|plans| plans.clone()).unwrap_or_default()
    }

    pub fn frame(&self) -> Arc<FleetFrame> {
        self.frames.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<FleetFrame>> {
        self.frames.subscribe()
    }

    /// Reloads the plans, bumping the revision only when they changed, and publishes a new frame.
    pub async fn refresh(&self, system: SystemLoad) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        let actors = missions::fleet(now).await?;
        let orders = orders::board().await?;
        let receipts = receipts::board().await?;
        let current = self.plans();

        let plans = if current.actors == actors
            && current.orders == orders
            && current.receipts == receipts
            && current.revision > 0
        {
            current
        } else {
            let plans = Arc::new(FleetPlans {
                revision: current.revision + 1,
                actors,
                orders,
                receipts,
            });
            if let Ok(mut slot) = self.plans.write() {
                *slot = plans.clone();
            }
            plans
        };

        self.frames.send_replace(Arc::new(frame(&plans, now, system)));

        Ok(())
    }
}

fn frame(plans: &FleetPlans, now: Timestamp, system: SystemLoad) -> FleetFrame {
    let actors = plans
        .actors
        .iter()
        .filter_map(|plan| {
            // Each browser words the status from the phase and stop, in its own language.
            let motion = match &plan.mission {
                Some(mission) => mission.motion_at(now),
                None => {
                    let (x, y) = plan.position_at(now)?;
                    Motion {
                        x,
                        y,
                        heading: 0.0,
                        distance: 0.0,
                        phase: Phase::Arrived,
                        stop: None,
                        progress: 1.0,
                        remaining_s: 0.0,
                    }
                }
            };

            Some(ActorState {
                code: plan.actor.code.clone(),
                mission: plan.mission.as_ref().map(|mission| mission.code.clone()),
                motion,
            })
        })
        .collect();

    FleetFrame {
        revision: plans.revision,
        server_time: now.as_millisecond(),
        actors,
        system,
    }
}
