use laravel::prelude::*;
use serde_json::{Value, json};

use crate::events::RealtimePing;

#[laravel::input]
#[validate(anyone)]
pub struct NewPing {
    #[validate(required, max_length(200))]
    message: String,
}

pub async fn store(Valid(ping): Valid<NewPing>) -> laravel::Result<Json<Value>> {
    RealtimePing { message: ping.message }.dispatch().await?;

    Ok(Json(json!({ "sent": true })))
}
