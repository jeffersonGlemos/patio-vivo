use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WorkerRole {
    Picker,
    ForkliftOperator,
    Driver,
}

#[model]
pub struct Worker {
    pub id: u64,
    pub code: String,
    pub name: String,
    pub role: WorkerRole,
    pub home_node_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
