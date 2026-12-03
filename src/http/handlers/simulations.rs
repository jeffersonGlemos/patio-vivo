use laravel::model::update;
use laravel::prelude::*;

use crate::actions::simulation;
use crate::models::Simulation;

#[laravel::input(fills = Simulation)]
#[validate(anyone)]
pub struct SimulationSettings {
    #[validate(required)]
    autopilot: bool,
    #[validate(required, min_value(10), max_value(600))]
    autopilot_every_s: i32,
    #[validate(required, between(0.5, 4.0))]
    pace: f64,
    #[validate(required)]
    manual_release: bool,
}

pub async fn update(Valid(input): Valid<SimulationSettings>) -> laravel::Result<Redirect> {
    let mut settings = Simulation::current().await?;
    update!(settings { ..input }).await?;
    simulation::changed(&settings).await?;

    Ok(Redirect::back())
}
