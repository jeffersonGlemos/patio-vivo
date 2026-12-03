use std::cell::OnceCell;

use app::support::viewer::Viewer;
use laravel::testing::prelude::*;

/// Authorizing a subscription only signs it with the app secret, so no Reverb server is needed.
fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "test"),
            ("REVERB_APP_KEY", "test-key"),
            ("REVERB_APP_SECRET", "test-secret"),
        ])
        .create()
}

#[laravel::test(app = app_with_reverb)]
async fn each_browser_joins_the_yard_as_a_guest_it_keeps(app: Application) {
    let join = || {
        app.post("/broadcasting/auth")
            .form([("socket_id", "1234.5678"), ("channel_name", "presence-waretrack")])
    };

    let guest = OnceCell::new();
    let first = join().await;
    first
        .assert_ok()
        .assert_json_path_where("channel_data", |data: String| data.contains("\"name\""))
        .assert_session_where("viewer", |viewer: Viewer| {
            !viewer.name.is_empty() && guest.set(viewer.id).is_ok()
        });
    let id = guest.get().expect("a guest identity");

    join()
        .with_cookies_from(&first)
        .await
        .assert_ok()
        .assert_json_path_where("channel_data", |data: String| data.contains(id.as_str()));
}

#[laravel::test]
async fn the_yard_page_tells_the_viewer_who_they_are(app: Application) {
    app.seed(app::seeders::warehouse).await;

    app.get("/waretrack")
        .await
        .assert_inertia()
        .component("WareTrack")
        .has("viewer.name")
        .has("frame.system.app.memoryMb");
}

#[laravel::test(app = app_with_reverb)]
async fn unknown_channels_are_refused(app: Application) {
    app.post("/broadcasting/auth")
        .form([("socket_id", "1234.5678"), ("channel_name", "presence-somewhere-else")])
        .await
        .assert_forbidden();
}
