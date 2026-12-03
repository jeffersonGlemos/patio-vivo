use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;

/// How the simulation runs. There is one row, which the control room edits.
#[model]
pub struct Simulation {
    pub id: u64,
    /// Generates an order every `autopilot_every_s` seconds while on.
    pub autopilot: bool,
    pub autopilot_every_s: i32,
    /// Multiplies speeds and divides dwell times for missions planned from now on.
    pub pace: f64,
    /// Holds packed orders until someone releases them for loading.
    pub manual_release: bool,
    pub autopilot_ran_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Simulation {
    /// The settings row, which the control tables migration creates.
    pub async fn current() -> laravel::Result<Self> {
        Self::query().first().await?.or_abort(500)
    }
}
