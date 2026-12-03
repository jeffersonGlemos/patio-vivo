use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::support::lang::Locale;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let locale = request
            .session()
            .map(Locale::for_session)
            .unwrap_or_else(|_| Locale::app());

        Ok(props! {
            name => laravel::config().app.name.clone(),
            locale => locale.code(),
            translations => locale.lines(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
