use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::realtime_pings;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/realtime/pings", realtime_pings::store);

    route.fallback(async || laravel::abort(404));
}
