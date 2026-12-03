use laravel::db::AnyTransaction;

/// The site plan, catalog, storage locations, stock ledger and fleet registry for WareTrack.
///
/// Geometry uses the site's local plan in metres (`x` east, `y` south, `z` up), the same frame
/// as the 3D scene, so no reprojection is needed between the database and the browser.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("warehouses", |table| {
            table.id();
            table.string("code").unique();
            table.string("name");
            table.enumeration("kind", ["dry", "crossdock", "cold"]);
            table.double("temp_min_c").nullable();
            table.double("temp_max_c").nullable();
            table.double("height_m");
            table.geometry("footprint").spatial_index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("docks", |table| {
            table.id();
            table.string("code").unique();
            table.string("name");
            table.foreign_id("warehouse_id").constrained().cascade_on_delete();
            table.geometry("door");
            table.timestamps();
        })
        .await?;

    // The routable network: roads for trucks, aisles and doors for forklifts and people.
    // `source`, `target`, `cost` and `reverse_cost` are the columns pgRouting expects.
    tx.schema()
        .create("yard_nodes", |table| {
            table.id();
            table.string("code").unique();
            table.string("kind").index();
            table.foreign_id("warehouse_id").nullable().constrained().cascade_on_delete();
            table.geometry("geom").spatial_index();
        })
        .await?;

    tx.schema()
        .create("yard_edges", |table| {
            table.id();
            table.big_integer("source").index();
            table.big_integer("target").index();
            table.double("cost");
            table.double("reverse_cost");
            table.boolean("allows_trucks");
            table.boolean("allows_forklifts");
            table.boolean("allows_people");
            table.geometry("geom").spatial_index();
        })
        .await?;

    // Geofences: warehouses' inner areas, dock bays, aisles, staging, packing and charging.
    tx.schema()
        .create("zones", |table| {
            table.id();
            table.string("code").unique();
            table.string("kind").index();
            table.string("name");
            table.foreign_id("warehouse_id").nullable().constrained().cascade_on_delete();
            table.geometry("geom").spatial_index();
        })
        .await?;

    tx.schema()
        .create("products", |table| {
            table.id();
            table.string("sku").unique();
            table.string("name");
            table.string("category").index();
            table.double("width_cm");
            table.double("height_cm");
            table.double("depth_cm");
            table.double("weight_kg");
            table.enumeration("storage", ["ambient", "chilled"]);
            table.timestamps();
        })
        .await?;

    // Every addressable slot: warehouse, aisle, side, bay (gôndola) and level, with its volume.
    tx.schema()
        .create("locations", |table| {
            table.id();
            table.string("code").unique();
            table.foreign_id("warehouse_id").constrained().cascade_on_delete();
            table.integer("aisle");
            table.char("side").length(1);
            table.integer("bay");
            table.integer("level");
            table.enumeration("kind", ["picking", "reserve"]);
            table.double("width_cm");
            table.double("height_cm");
            table.double("depth_cm");
            table.double("max_weight_kg");
            table.foreign_id("node_id").nullable().references("yard_nodes");
            table.geometry("geom").spatial_index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("stock", |table| {
            table.id();
            table.foreign_id("location_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.string("lot");
            table.date("expires_on").nullable();
            table.integer("quantity");
            table.integer("reserved").default(0);
            table.timestamps();
            table.unique(["location_id", "product_id", "lot"]);
        })
        .await?;

    // The ledger: stock is the sum of these movements, never edited in place without one.
    tx.schema()
        .create("stock_movements", |table| {
            table.id();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.string("lot");
            table.foreign_id("from_location_id").nullable().references("locations").null_on_delete();
            table.foreign_id("to_location_id").nullable().references("locations").null_on_delete();
            table.integer("quantity");
            table.string("reason").index();
            table.string("reference").nullable();
            table.timestamp("created_at").use_current();
        })
        .await?;

    tx.schema()
        .create("vehicles", |table| {
            table.id();
            table.string("code").unique();
            table.enumeration("type", ["truck", "forklift"]).index();
            table.string("name");
            table.string("plate").nullable();
            table.string("carrier").nullable();
            table.double("max_speed_mps");
            table.double("capacity_kg");
            table.foreign_id("home_node_id").nullable().references("yard_nodes").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("workers", |table| {
            table.id();
            table.string("code").unique();
            table.string("name");
            table.enumeration("role", ["picker", "forklift_operator", "driver"]).index();
            table.foreign_id("home_node_id").nullable().references("yard_nodes").null_on_delete();
            table.timestamps();
        })
        .await
}
