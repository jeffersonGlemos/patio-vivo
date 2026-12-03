use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VehicleType {
    Truck,
    Forklift,
}

#[model]
pub struct Vehicle {
    pub id: u64,
    pub code: String,
    #[column("type")]
    pub vehicle_type: VehicleType,
    pub name: String,
    pub plate: Option<String>,
    pub carrier: Option<String>,
    pub max_speed_mps: f64,
    pub capacity_kg: f64,
    pub home_node_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
