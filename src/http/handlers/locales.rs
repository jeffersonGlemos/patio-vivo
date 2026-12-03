use laravel::prelude::*;
use laravel::session::Session;

#[laravel::input]
#[validate(anyone)]
pub struct ChosenLocale {
    #[validate(required, one_of("pt_BR", "en"))]
    locale: String,
}

/// Remembers the visitor's language for the rest of their session.
pub async fn update(session: Session, Valid(input): Valid<ChosenLocale>) -> Redirect {
    session.put("locale", &input.locale);

    Redirect::back()
}
