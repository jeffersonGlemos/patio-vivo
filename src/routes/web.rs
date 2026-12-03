use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{
    control_room, dock_visits, fleet_streams, locales, mission_cancellations, mission_pauses, notices, order_releases,
    realtime, realtime_streams, simulations, waretrack, waretrack_missions, waretrack_orders, waretrack_receipts,
    welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.put("/locale", locales::update);
    route.get("/realtime", realtime::show);
    route.get("/realtime/stream", realtime_streams::show);
    route.get("/waretrack", waretrack::show);
    route.get("/waretrack/fleet", fleet_streams::show);
    route.post("/waretrack/orders", waretrack_orders::store);
    route.post("/waretrack/receipts", waretrack_receipts::store);
    route.post("/waretrack/orders/{code}/release", order_releases::store);

    route.get("/waretrack/control", control_room::show);
    route.put("/waretrack/simulation", simulations::update);
    route.post("/waretrack/missions", waretrack_missions::store);
    route.post("/waretrack/missions/{code}/pause", mission_pauses::store);
    route.delete("/waretrack/missions/{code}/pause", mission_pauses::destroy);
    route.post("/waretrack/missions/{code}/cancellation", mission_cancellations::store);
    route.post("/waretrack/dock-visits", dock_visits::store);
    route.post("/waretrack/notices", notices::store);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
