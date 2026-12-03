use laravel::db::AnyTransaction;

/// Orders and the work that ships them: what to pick and where, the boxes it goes out in, and the
/// dock visits that load it. Every dock visit, ordered or not, holds a dock appointment.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.string("code").unique();
            table.string("customer");
            table.string("city");
            table.foreign_id("warehouse_id").constrained().cascade_on_delete();
            table
                .enumeration(
                    "status",
                    ["received", "reserved", "picking", "packed", "loading", "shipped", "cancelled"],
                )
                .default("received")
                .index();
            table.string("note").nullable();
            table.double("volume_m3").default(0.0);
            table.double("weight_kg").default(0.0);
            table.integer("pallets").default(0);
            table.foreign_id("picker_id").nullable().references("workers").null_on_delete();
            table.foreign_id("forklift_id").nullable().references("vehicles").null_on_delete();
            table.foreign_id("truck_id").nullable().references("vehicles").null_on_delete();
            table.foreign_id("dock_id").nullable().references("docks").null_on_delete();
            table.timestamp("shipped_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("order_lines", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.integer("quantity");
            table.integer("reserved").default(0);
            table.integer("picked").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("pick_tasks", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("order_line_id").constrained().cascade_on_delete();
            table.foreign_id("stock_id").references("stock").cascade_on_delete();
            table.foreign_id("location_id").constrained().cascade_on_delete();
            table.integer("quantity");
            table.integer("sequence");
            table.timestamp("picked_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("boxes", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("code").unique();
            table.string("kind");
            table.double("volume_m3");
            table.double("fill_m3");
            table.double("weight_kg");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("dock_appointments", |table| {
            table.id();
            table.foreign_id("dock_id").constrained().cascade_on_delete();
            table.foreign_id("vehicle_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").nullable().constrained().cascade_on_delete();
            table.enumeration("operation", ["loading", "unloading"]);
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.timestamps();

            table.index(["dock_id", "ends_at"]);
        })
        .await?;

    tx.schema()
        .create("shipments", |table| {
            table.id();
            table.foreign_id("order_id").unique().constrained().cascade_on_delete();
            table.foreign_id("vehicle_id").constrained().cascade_on_delete();
            table.foreign_id("dock_id").constrained().cascade_on_delete();
            table.timestamp("departed_at");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("missions", |table| {
            table.foreign_id("order_id").nullable().references("orders").cascade_on_delete();
        })
        .await
}
