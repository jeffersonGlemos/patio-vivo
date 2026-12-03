use laravel::db::AnyTransaction;

/// Mission labels become translatable texts (a key and its parameters), like stop labels inside
/// the route. Existing labels are kept as plain strings.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    laravel::db::query!(tx, "ALTER TABLE missions ALTER COLUMN label TYPE jsonb USING to_jsonb(label)")
        .statement()
        .await?;

    Ok(())
}
