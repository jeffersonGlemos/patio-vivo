use laravel::prelude::*;

use crate::actions::activity;
use crate::support::lang::Text;

#[laravel::input]
#[validate(anyone)]
pub struct NewNotice {
    // Translation keys: the page words them in the reader's language.
    #[validate(
        required.message("validation.notice_required"),
        max_length(160).message("validation.notice_too_long")
    )]
    message: String,
}

/// A message from the control room, shown on every screen watching the yard.
pub async fn store(Valid(notice): Valid<NewNotice>) -> laravel::Result<Redirect> {
    activity::record("notice", Text::from(notice.message), None).await?;

    Ok(Redirect::back())
}
