use laravel::db::AnyTransaction;

/// What the control room needs: one row of simulation settings, the activity log every screen
/// follows, the missions each dock visit pairs up, and orders held for a manual release.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("simulations", |table| {
            table.id();
            table.boolean("autopilot").default(false);
            table.integer("autopilot_every_s").default(45);
            table.double("pace").default(1.0);
            table.boolean("manual_release").default(false);
            table.timestamp("autopilot_ran_at").nullable();
            table.timestamps();
        })
        .await?;
    laravel::db::query!(tx, "INSERT INTO simulations (created_at, updated_at) VALUES (now(), now())")
        .insert()
        .await?;

    tx.schema()
        .create("activities", |table| {
            table.id();
            table.string("kind").index();
            table.jsonb("message");
            table.string("subject").nullable();
            table.timestamp("created_at").index();
        })
        .await?;

    tx.schema()
        .alter("dock_appointments", |table| {
            table.foreign_id("truck_mission_id").nullable().references("missions").null_on_delete();
            table.foreign_id("forklift_mission_id").nullable().references("missions").null_on_delete();
        })
        .await?;

    tx.schema()
        .alter("orders", |table| {
            table.boolean("awaiting_release").default(false);
        })
        .await?;

    Ok(())
}
