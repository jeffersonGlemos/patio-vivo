mod handle_inertia_requests;

use laravel::context;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::support::lang::{LOCALE_CONTEXT, Locale};

/// Makes the visitor's language the one every message of this request is written in.
#[middleware]
pub async fn use_visitor_locale(request: Request, next: Next) -> Response {
    if let Ok(session) = request.session() {
        context::add_hidden(LOCALE_CONTEXT, Locale::for_session(session).code().to_string());
    }

    next.run(request).await
}

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}
