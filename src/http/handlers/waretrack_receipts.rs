use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::receipts;
use crate::workflows::ReceiveGoods;

#[laravel::input]
#[validate(anyone)]
pub struct NewReceipt {
    #[validate(required, one_of("WH-A", "WH-B", "WH-C"))]
    warehouse: String,
}

/// A supplier's delivery for the warehouse, handed straight to receiving.
pub async fn store(Valid(receipt): Valid<NewReceipt>) -> laravel::Result<Json<Value>> {
    let id = receipts::random(&receipt.warehouse).await?;
    ReceiveGoods { receipt_id: id }
        .start()
        .unique(format!("receipts.{id}"))
        .await?;

    Ok(Json(json!({ "id": id })))
}
