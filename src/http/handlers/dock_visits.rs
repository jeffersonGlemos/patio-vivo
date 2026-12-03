use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::dock_operations::{self, Operation};
use crate::actions::missions::DispatchError;

#[laravel::input]
#[validate(anyone)]
/// Messages here are translation keys: the page words them in the reader's language.
pub struct NewDockVisit {
    #[validate(required, starts_with("TRK-"), max_length(20))]
    truck: String,
    #[validate(required, one_of("D-01", "D-02", "D-03", "D-04", "D-05", "D-06"))]
    dock: String,
    #[validate(required, one_of("loading", "unloading"))]
    operation: String,
    #[validate(
        required.message("validation.pallets"),
        min_value(1).message("validation.pallets"),
        max_value(12).message("validation.pallets"),
        invalid = "validation.pallets"
    )]
    pallets: u32,
    #[validate(
        required,
        one_of(
            "cargo.dry_goods",
            "cargo.returns",
            "cargo.supplies",
            "cargo.orders",
            "cargo.electronics",
            "cargo.packaging",
            "cargo.beverages",
            "cargo.chilled"
        )
    )]
    cargo: String,
}

/// Sends a truck to a dock; it backs in once the bay is free and a forklift works the pallets.
pub async fn store(Valid(input): Valid<NewDockVisit>) -> laravel::Result<Redirect> {
    let operation = match input.operation.as_str() {
        "loading" => Operation::Loading,
        _ => Operation::Unloading,
    };

    match dock_operations::dispatch(&input.truck, &input.dock, operation, input.pallets, &input.cargo).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) if error.is::<DispatchError>() => invalid!(truck => error.to_string()),
        Err(error) => Err(error),
    }
}
