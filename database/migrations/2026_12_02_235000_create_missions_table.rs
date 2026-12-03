use laravel::db::AnyTransaction;

/// A mission is a plan, never a live state: the route, when it starts and how fast it goes.
/// Position, phase and ETA are derived from it at read time (see `support::motion`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("missions", |table| {
            table.id();
            table.string("code").unique();
            table.foreign_id("vehicle_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("worker_id").nullable().constrained().cascade_on_delete();
            table.string("purpose").index();
            table.string("label");
            table.jsonb("route");
            table.double("length_m");
            table.double("speed_mps");
            table.timestamp("started_at");
            table.timestamp("paused_at").nullable();
            table.big_integer("paused_ms").default(0);
            table.timestamp("cancelled_at").nullable();
            table.geometry("geom").spatial_index();
            table.timestamps();

            table.index(["vehicle_id", "started_at"]);
            table.index(["worker_id", "started_at"]);
        })
        .await
}
