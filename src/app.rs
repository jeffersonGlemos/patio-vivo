use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::{Application, inertia, model};

use crate::actions::simulation;
use crate::http::middleware::{HandleInertiaRequests, example_middleware, use_visitor_locale};
use crate::models::User;
use crate::routes;
use crate::services::fleet;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_ticks(|ticks, _| {
            ticks
                .every(1.seconds(), fleet::tick)
                .name("fleet")
                .when(|host| host.is_server())
                .immediately();
            ticks
                .every(5.seconds(), simulation::autopilot)
                .name("autopilot")
                .when(|host| host.is_server());
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(use_visitor_locale)
                    .append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
