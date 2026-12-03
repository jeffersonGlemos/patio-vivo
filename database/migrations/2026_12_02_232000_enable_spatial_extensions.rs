use laravel::db::AnyTransaction;

/// PostGIS stores the yard and warehouse geometry; pgRouting finds routes over its aisles and roads.
/// The database image must ship both (see `docker/postgres/Dockerfile` at the sandbox root).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE EXTENSION IF NOT EXISTS postgis").statement().await?;
    tx.query("CREATE EXTENSION IF NOT EXISTS pgrouting").statement().await?;

    Ok(())
}
