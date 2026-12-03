//! Shortest paths and nearest nodes over the yard network, with pgRouting and PostGIS.

use laravel::db;

/// Which edges an actor may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Road,
    Forklift,
    Foot,
}

impl Network {
    fn edges(self) -> &'static str {
        match self {
            Network::Road => "SELECT id, source, target, cost, reverse_cost FROM yard_edges WHERE allows_trucks",
            Network::Forklift => "SELECT id, source, target, cost, reverse_cost FROM yard_edges WHERE allows_forklifts",
            Network::Foot => "SELECT id, source, target, cost, reverse_cost FROM yard_edges WHERE allows_people",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Network::Road => "road",
            Network::Forklift => "forklift",
            Network::Foot => "foot",
        }
    }
}

#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Waypoint {
    pub code: String,
    pub x: f64,
    pub y: f64,
}

/// The nodes from `from` to `to`, both included, or nothing when the network doesn't connect them.
pub async fn shortest_path(network: Network, from: &str, to: &str) -> laravel::Result<Vec<Waypoint>> {
    if from == to {
        return Ok(node(from).await?.into_iter().collect());
    }

    let edges = network.edges();

    db::query!(
        "SELECT n.code, ST_X(n.geom) AS x, ST_Y(n.geom) AS y
         FROM pgr_dijkstra(
             {edges},
             (SELECT id FROM yard_nodes WHERE code = {from}),
             (SELECT id FROM yard_nodes WHERE code = {to}),
             true
         ) AS step
         JOIN yard_nodes n ON n.id = step.node
         ORDER BY step.seq"
    )
    .select_as()
    .await
}

pub async fn node(code: &str) -> laravel::Result<Option<Waypoint>> {
    db::query!("SELECT code, ST_X(geom) AS x, ST_Y(geom) AS y FROM yard_nodes WHERE code = {code}")
        .select_one_as()
        .await
}

/// The node closest to a point among those the network reaches, by PostGIS's KNN index.
pub async fn nearest_node(network: Network, x: f64, y: f64) -> laravel::Result<Option<Waypoint>> {
    let network = network.name();

    db::query!(
        "SELECT n.code, ST_X(n.geom) AS x, ST_Y(n.geom) AS y FROM yard_nodes n
         WHERE EXISTS (
             SELECT 1 FROM yard_edges e
             WHERE (e.source = n.id OR e.target = n.id)
             AND CASE {network} WHEN 'road' THEN e.allows_trucks WHEN 'forklift' THEN e.allows_forklifts ELSE e.allows_people END
         )
         ORDER BY n.geom <-> ST_MakePoint({x}, {y}) LIMIT 1"
    )
    .select_one_as()
    .await
}
