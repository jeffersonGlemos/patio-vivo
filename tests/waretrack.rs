use app::seeders;
use app::support::site_plan;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_places_every_storage_slot_with_its_stock(app: Application) {
    app.seed(seeders::warehouse).await;
    let slots = site_plan::plan().slots.len();

    app.get("/waretrack")
        .await
        .assert_inertia()
        .component("WareTrack")
        .has_count("site.warehouses", 3)
        .has_count("site.docks", 6)
        .has("fleet.actors")
        .has("frame.serverTime")
        .has_count("locations", slots)
        .first("locations", |slot| {
            slot.equals("code", "A-01-D-01-1")
                .equals("warehouse", "WH-A")
                .equals("kind", "picking")
                .satisfies("capacityM3", |m3: f64| (m3 - 0.9975).abs() < 1e-6)
                .etc()
        })
        .each("locations", |slot| {
            slot.satisfies("usedM3", |m3: f64| m3 <= 0.9975).has("lines").etc()
        });
}
