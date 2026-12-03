//! The fixed layout of the site the yard map draws: its warehouses and their dock doors.

use laravel::db;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SiteWarehouse {
    pub code: String,
    pub name: String,
    /// `dry`, `crossdock` or `cold`.
    pub kind: String,
    pub temp_min_c: Option<f64>,
    pub temp_max_c: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SiteDock {
    pub code: String,
    pub name: String,
    pub warehouse: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Site {
    pub warehouses: Vec<SiteWarehouse>,
    pub docks: Vec<SiteDock>,
}

pub async fn layout() -> laravel::Result<Site> {
    let warehouses =
        db::query!("SELECT code, name, kind::text AS kind, temp_min_c, temp_max_c FROM warehouses ORDER BY code")
            .select_as()
            .await?;
    let docks = db::query!(
        "SELECT d.code, d.name, w.code AS warehouse
         FROM docks d JOIN warehouses w ON w.id = d.warehouse_id
         ORDER BY d.code"
    )
    .select_as()
    .await?;

    Ok(Site { warehouses, docks })
}
