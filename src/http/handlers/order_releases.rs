use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::orders::{self, OrderError};

/// Lets a packed order that was held for release go on to a dock.
pub async fn store(Params(code): Params<String>) -> laravel::Result<Redirect> {
    match orders::release(&code).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if error.is::<OrderError>() => invalid!(order => error.to_string()),
        Err(error) => Err(error),
    }
}
