use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::missions::{self, DispatchError};

/// Pauses a mission and the work chained to it.
pub async fn store(Params(code): Params<String>) -> laravel::Result<Redirect> {
    match missions::pause(&code).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if error.is::<DispatchError>() => invalid!(mission => error.to_string()),
        Err(error) => Err(error),
    }
}

/// Resumes it, with everything that froze along with it.
pub async fn destroy(Params(code): Params<String>) -> laravel::Result<Redirect> {
    match missions::resume(&code).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if error.is::<DispatchError>() => invalid!(mission => error.to_string()),
        Err(error) => Err(error),
    }
}
