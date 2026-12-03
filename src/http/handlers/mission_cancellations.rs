use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::missions::{self, DispatchError};

/// Cancels a mission and the work chained to it, unless an order depends on it.
pub async fn store(Params(code): Params<String>) -> laravel::Result<Redirect> {
    match missions::cancel(&code).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if error.is::<DispatchError>() => invalid!(mission => error.to_string()),
        Err(error) => Err(error),
    }
}
