use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::missions::{self, DispatchError};

#[laravel::input]
#[validate(anyone)]
pub struct NewMission {
    #[validate(required, max_length(20))]
    actor: String,
    /// Bays and dock doors are reached only through a dock visit, which books them.
    #[validate(
        required,
        max_length(20),
        not_regex(r"-(BAY|DOOR)\z").message("validation.bay_or_door")
    )]
    to: String,
    #[validate(
        required,
        min_value(1).message("validation.wait"),
        max_value(600).message("validation.wait")
    )]
    wait_s: i32,
}

/// A manual mission, which starts once the actor's planned work is done.
pub async fn store(Valid(input): Valid<NewMission>) -> laravel::Result<Redirect> {
    match missions::start(&input.actor, &input.to, f64::from(input.wait_s)).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if error.is::<DispatchError>() => invalid!(actor => error.to_string()),
        Err(error) => Err(error),
    }
}
