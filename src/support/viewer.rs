//! Who is watching the yard. The sandbox has no login, so each browser session gets a guest
//! identity the first time it asks, and keeps it for as long as the session lives.

use laravel::session::Session;
use serde::{Deserialize, Serialize};

const NAMES: [&str; 12] = [
    "Ipê",
    "Jatobá",
    "Aroeira",
    "Peroba",
    "Cedro",
    "Jacarandá",
    "Angico",
    "Imbuia",
    "Buriti",
    "Andiroba",
    "Pequi",
    "Sucupira",
];
const COLORS: [&str; 8] = [
    "#2563eb", "#db2777", "#059669", "#d97706", "#7c3aed", "#0891b2", "#dc2626", "#4f46e5",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub id: String,
    /// A Brazilian tree; screens show it as "Guest Ipê" or "Visitante Ipê" in their own language.
    pub name: String,
    pub color: String,
}

impl Viewer {
    pub fn for_session(session: &Session) -> Viewer {
        if let Some(viewer) = session.get::<Viewer>("viewer") {
            return viewer;
        }

        let id = laravel::str::random(12);
        let seed: usize = id.bytes().map(usize::from).sum();
        let viewer = Viewer {
            name: NAMES[seed % NAMES.len()].to_string(),
            color: COLORS[seed / NAMES.len() % COLORS.len()].to_string(),
            id,
        };
        session.put("viewer", &viewer);

        viewer
    }
}
