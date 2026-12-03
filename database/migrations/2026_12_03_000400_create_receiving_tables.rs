use laravel::db::AnyTransaction;

/// Goods coming in: a receipt announces what a supplier sends, its lines say how much of each
/// product was expected, counted and given a place, and each pallet carries the slot suggested
/// for it with the moments it reaches the staging area, leaves it, and lands in its slot.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("receipts", |table| {
            table.id();
            table.string("code").unique();
            table.string("supplier");
            table.foreign_id("warehouse_id").constrained().cascade_on_delete();
            table
                .enumeration(
                    "status",
                    ["scheduled", "unloading", "checking", "putaway", "stored", "cancelled"],
                )
                .default("scheduled")
                .index();
            table.jsonb("note").nullable();
            table.foreign_id("dock_id").nullable().references("docks").null_on_delete();
            table.foreign_id("truck_id").nullable().references("vehicles").null_on_delete();
            table.foreign_id("forklift_id").nullable().references("vehicles").null_on_delete();
            table.foreign_id("checker_id").nullable().references("workers").null_on_delete();
            table.timestamp("stored_at").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("receipt_lines", |table| {
            table.id();
            table.foreign_id("receipt_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.string("lot");
            table.date("expires_on").nullable();
            table.integer("expected");
            table.integer("planned").default(0);
            table.integer("counted").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("receipt_pallets", |table| {
            table.id();
            table.foreign_id("receipt_id").constrained().cascade_on_delete();
            table.foreign_id("receipt_line_id").constrained().cascade_on_delete();
            table.foreign_id("location_id").constrained().cascade_on_delete();
            table.integer("number");
            table.integer("quantity");
            table.timestamp("staged_at").nullable();
            table.timestamp("taken_at").nullable();
            table.timestamp("stored_at").nullable();
            table.timestamp("posted_at").nullable();
            table.timestamps();
            table.index(["location_id", "posted_at"]);
        })
        .await?;
    tx.schema()
        .alter("missions", |table| {
            table.foreign_id("receipt_id").nullable().references("receipts").cascade_on_delete();
        })
        .await
}
