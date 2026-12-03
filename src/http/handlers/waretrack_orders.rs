use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::orders;
use crate::workflows::FulfillOrder;

#[laravel::input]
#[validate(anyone)]
pub struct NewOrder {
    #[validate(required, one_of("WH-A", "WH-B", "WH-C"))]
    warehouse: String,
}

/// A generated order for the warehouse, handed straight to fulfilment.
pub async fn store(Valid(order): Valid<NewOrder>) -> laravel::Result<Json<Value>> {
    let id = orders::random(&order.warehouse).await?;
    FulfillOrder { order_id: id }
        .start()
        .unique(format!("orders.{id}"))
        .await?;

    Ok(Json(json!({ "id": id })))
}
