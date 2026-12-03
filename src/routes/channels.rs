use laravel::broadcast::{Channels, Member};
use laravel::prelude::*;

use crate::support::viewer::Viewer;

pub fn routes(channel: &mut Channels) {
    channel.presence("waretrack", waretrack);
}

async fn waretrack(session: Session) -> laravel::Result<Option<Member>> {
    let viewer = Viewer::for_session(&session);

    Ok(Some(Member::new(viewer.id.clone(), viewer)?))
}
