//! The site plan in local metres: `x` grows east and `y` towards the front road (the scene's `z`).
//! Racks, the routable network and the geofences all derive from the building specs.

use crate::models::WarehouseKind;

pub const BAY_WIDTH: f64 = 1.0;
pub const RACK_DEPTH: f64 = 1.0;
pub const AISLE_WIDTH: f64 = 2.6;
pub const LEVEL_HEIGHT: f64 = 1.2;
pub const FIRST_BEAM: f64 = 0.15;
const WALL_MARGIN: f64 = 0.6;
const CROSS_AISLE: f64 = 2.4;

pub const ROAD_FRONT_Y: f64 = 22.0;
const LOOP: (f64, f64, f64, f64, f64) = (-40.0, 40.0, -32.0, 22.0, 5.0);
const HIGHWAY_Y: f64 = 36.0;
const CONNECTOR_X: f64 = 30.0;
const TRUCK_LENGTH: f64 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideDoor {
    East,
    West,
}

#[derive(Debug, Clone)]
pub struct WarehouseSpec {
    pub code: &'static str,
    pub letter: char,
    pub name: &'static str,
    pub kind: WarehouseKind,
    pub center: (f64, f64),
    /// Width (x), height and depth (y).
    pub size: (f64, f64, f64),
    pub docks: &'static [(&'static str, f64)],
    pub levels: u32,
    pub staging_depth: f64,
    pub back_aisle: bool,
    pub side_door: Option<SideDoor>,
    pub temperature: Option<(f64, f64)>,
}

impl WarehouseSpec {
    pub fn front(&self) -> f64 {
        self.center.1 + self.size.2 / 2.0
    }

    pub fn back(&self) -> f64 {
        self.center.1 - self.size.2 / 2.0
    }

    pub fn west(&self) -> f64 {
        self.center.0 - self.size.0 / 2.0
    }

    pub fn east(&self) -> f64 {
        self.center.0 + self.size.0 / 2.0
    }

    pub fn cross_aisle_y(&self) -> f64 {
        self.front() - self.staging_depth - CROSS_AISLE / 2.0
    }
}

pub fn warehouses() -> Vec<WarehouseSpec> {
    vec![
        WarehouseSpec {
            code: "WH-A",
            letter: 'A',
            name: "Armazém A",
            kind: WarehouseKind::Dry,
            center: (-17.0, -6.0),
            size: (22.0, 7.0, 14.0),
            docks: &[("D-01", -6.5), ("D-02", 0.0), ("D-03", 6.5)],
            levels: 5,
            staging_depth: 3.0,
            back_aisle: true,
            side_door: Some(SideDoor::East),
            temperature: None,
        },
        WarehouseSpec {
            code: "WH-B",
            letter: 'B',
            name: "Armazém B",
            kind: WarehouseKind::Dry,
            center: (15.0, -6.0),
            size: (22.0, 7.0, 14.0),
            docks: &[("D-04", -6.5), ("D-05", 0.0), ("D-06", 6.5)],
            levels: 5,
            staging_depth: 3.0,
            back_aisle: true,
            side_door: Some(SideDoor::West),
            temperature: None,
        },
        WarehouseSpec {
            code: "WH-C",
            letter: 'C',
            name: "Câmara Fria C",
            kind: WarehouseKind::Cold,
            center: (-1.0, -23.0),
            size: (18.0, 5.0, 8.0),
            docks: &[],
            levels: 3,
            staging_depth: 0.0,
            back_aisle: false,
            side_door: None,
            temperature: Some((-2.0, 4.0)),
        },
    ]
}

#[derive(Debug, Clone)]
pub struct DockDoor {
    pub code: &'static str,
    pub name: String,
    pub warehouse: &'static str,
    pub door: (f64, f64),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub code: String,
    pub kind: &'static str,
    pub warehouse: Option<&'static str>,
    pub at: (f64, f64),
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub trucks: bool,
    pub forklifts: bool,
    pub people: bool,
}

#[derive(Debug, Clone)]
pub struct Zone {
    pub code: String,
    pub kind: &'static str,
    pub name: String,
    pub warehouse: Option<&'static str>,
    pub rect: (f64, f64, f64, f64),
}

#[derive(Debug, Clone)]
pub struct Slot {
    pub code: String,
    pub warehouse: &'static str,
    pub aisle: i32,
    pub side: char,
    pub bay: i32,
    pub level: i32,
    pub kind: &'static str,
    pub at: (f64, f64),
    pub z: f64,
    pub node: String,
}

#[derive(Debug, Default)]
pub struct SitePlan {
    pub docks: Vec<DockDoor>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub zones: Vec<Zone>,
    pub slots: Vec<Slot>,
}

impl SitePlan {
    fn node(&mut self, code: impl Into<String>, kind: &'static str, warehouse: Option<&'static str>, at: (f64, f64)) {
        self.nodes.push(Node {
            code: code.into(),
            kind,
            warehouse,
            at: (round(at.0), round(at.1)),
        });
    }

    fn edge(&mut self, from: impl Into<String>, to: impl Into<String>, access: Access) {
        let (trucks, forklifts, people) = match access {
            Access::Road => (true, false, false),
            Access::Floor => (false, true, true),
            Access::Forklift => (false, true, false),
        };
        self.edges.push(Edge {
            from: from.into(),
            to: to.into(),
            trucks,
            forklifts,
            people,
        });
    }

    fn zone(
        &mut self,
        code: impl Into<String>,
        kind: &'static str,
        name: impl Into<String>,
        warehouse: Option<&'static str>,
        rect: (f64, f64, f64, f64),
    ) {
        let rect = (round(rect.0), round(rect.1), round(rect.2), round(rect.3));
        self.zones.push(Zone {
            code: code.into(),
            kind,
            name: name.into(),
            warehouse,
            rect,
        });
    }

    fn chain(&mut self, codes: &[String], access: Access) {
        for pair in codes.windows(2) {
            self.edge(pair[0].clone(), pair[1].clone(), access);
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Access {
    Road,
    Floor,
    Forklift,
}

pub fn plan() -> SitePlan {
    let mut plan = SitePlan::default();

    for spec in warehouses() {
        add_warehouse(&mut plan, &spec);
    }

    add_yard(&mut plan);

    plan
}

/// Back-to-back rack pairs run front to back; docks, packing and doors hang off the cross aisle.
fn add_warehouse(plan: &mut SitePlan, spec: &WarehouseSpec) {
    let wh = Some(spec.code);
    let letter = spec.letter;
    let front = spec.front();
    let cross_y = spec.cross_aisle_y();
    let rack_front = cross_y - CROSS_AISLE / 2.0;
    let rack_back = if spec.back_aisle {
        spec.back() + WALL_MARGIN + CROSS_AISLE
    } else {
        spec.back() + WALL_MARGIN
    };
    let bays = ((rack_front - rack_back) / BAY_WIDTH).floor() as i32;
    let bay_offset = (rack_front - rack_back - f64::from(bays) * BAY_WIDTH) / 2.0;
    let back_y = spec.back() + WALL_MARGIN + CROSS_AISLE / 2.0;

    let module = 2.0 * RACK_DEPTH + AISLE_WIDTH;
    let usable = spec.size.0 - 2.0 * WALL_MARGIN;
    let aisles = (usable / module).floor() as i32;
    let start_x = spec.west() + WALL_MARGIN + (usable - f64::from(aisles) * module) / 2.0;

    plan.zone(
        spec.code,
        "building",
        spec.name,
        wh,
        (spec.west(), spec.back(), spec.east(), front),
    );

    let mut cross: Vec<(f64, String)> = Vec::new();
    let mut back: Vec<String> = Vec::new();

    for aisle in 1..=aisles {
        let x0 = start_x + f64::from(aisle - 1) * module;
        let aisle_x = x0 + RACK_DEPTH + AISLE_WIDTH / 2.0;
        let cross_code = format!("{letter}-X{aisle:02}");
        plan.node(&cross_code, "cross_aisle", wh, (aisle_x, cross_y));
        cross.push((aisle_x, cross_code.clone()));

        let mut chain = vec![cross_code];

        for bay in 1..=bays {
            let bay_y = rack_front - bay_offset - (f64::from(bay) - 0.5) * BAY_WIDTH;
            let node = format!("{letter}-A{aisle:02}-B{bay:02}");
            plan.node(&node, "aisle", wh, (aisle_x, bay_y));
            chain.push(node.clone());

            for (side, rack_x) in [
                ('E', x0 + RACK_DEPTH / 2.0),
                ('D', x0 + RACK_DEPTH + AISLE_WIDTH + RACK_DEPTH / 2.0),
            ] {
                for level in 1..=spec.levels as i32 {
                    plan.slots.push(Slot {
                        code: format!("{letter}-{aisle:02}-{side}-{bay:02}-{level}"),
                        warehouse: spec.code,
                        aisle,
                        side,
                        bay,
                        level,
                        kind: if level == 1 { "picking" } else { "reserve" },
                        at: (round(rack_x), round(bay_y)),
                        z: round(FIRST_BEAM + f64::from(level - 1) * LEVEL_HEIGHT),
                        node: node.clone(),
                    });
                }
            }
        }

        if spec.back_aisle {
            let code = format!("{letter}-Y{aisle:02}");
            plan.node(&code, "back_aisle", wh, (aisle_x, back_y));
            chain.push(code.clone());
            back.push(code);
        }

        plan.chain(&chain, Access::Floor);
        plan.zone(
            format!("{letter}-AISLE-{aisle:02}"),
            "aisle",
            format!("Corredor {aisle:02}"),
            wh,
            (
                aisle_x - AISLE_WIDTH / 2.0,
                rack_back,
                aisle_x + AISLE_WIDTH / 2.0,
                rack_front,
            ),
        );
    }

    plan.chain(&back, Access::Floor);

    for (index, (dock, offset)) in spec.docks.iter().enumerate() {
        let x = spec.center.0 + offset;
        let number = &dock[2..];
        plan.docks.push(DockDoor {
            code: dock,
            name: format!("Doca {number}"),
            warehouse: spec.code,
            door: (x, front),
        });

        let on_cross = format!("{dock}-X");
        plan.node(&on_cross, "cross_aisle", wh, (x, cross_y));
        cross.push((x, on_cross.clone()));
        plan.node(
            format!("{dock}-STG"),
            "staging",
            wh,
            (x, front - spec.staging_depth / 2.0),
        );
        plan.node(format!("{dock}-DOOR"), "dock_door", wh, (x, front + 0.3));
        plan.node(
            format!("{dock}-BAY"),
            "dock_bay",
            None,
            (x, front + 0.6 + TRUCK_LENGTH / 2.0),
        );
        plan.node(format!("{dock}-RD"), "road", None, (x, ROAD_FRONT_Y));

        plan.chain(
            &[on_cross, format!("{dock}-STG"), format!("{dock}-DOOR")],
            Access::Floor,
        );
        plan.edge(format!("{dock}-DOOR"), format!("{dock}-BAY"), Access::Forklift);
        plan.edge(format!("{dock}-BAY"), format!("{dock}-RD"), Access::Road);

        plan.zone(
            format!("{dock}-STG"),
            "staging",
            format!("Pré-embarque {}", index + 1),
            wh,
            (x - 1.7, front - spec.staging_depth, x + 1.7, front),
        );
        plan.zone(
            format!("{dock}-BAY"),
            "dock_bay",
            format!("Vaga Doca {number}"),
            None,
            (x - 1.8, front + 0.6, x + 1.8, front + 0.6 + TRUCK_LENGTH),
        );
    }

    if spec.staging_depth > 0.0 {
        let x = spec.center.0 + 3.25;
        let pack = format!("{letter}-PACK");
        let on_cross = format!("{letter}-PACK-X");
        plan.node(&pack, "packing", wh, (x, front - spec.staging_depth / 2.0));
        plan.node(&on_cross, "cross_aisle", wh, (x, cross_y));
        cross.push((x, on_cross.clone()));
        plan.edge(on_cross, pack, Access::Floor);
        plan.zone(
            format!("{letter}-PACK"),
            "packing",
            format!("Embalagem {letter}"),
            wh,
            (
                spec.center.0 + 2.0,
                front - spec.staging_depth,
                spec.center.0 + 4.5,
                front,
            ),
        );
    }

    let door = match (spec.side_door, spec.staging_depth > 0.0) {
        (Some(SideDoor::East), _) => Some(((spec.east() - WALL_MARGIN, cross_y), (spec.east(), cross_y))),
        (Some(SideDoor::West), _) => Some(((spec.west() + WALL_MARGIN, cross_y), (spec.west(), cross_y))),
        (None, false) => Some(((spec.center.0, cross_y), (spec.center.0, front))),
        (None, true) => None,
    };

    if let Some((inside, outside)) = door {
        let on_cross = format!("{letter}-DOOR-X");
        let door_code = format!("{letter}-DOOR");
        plan.node(&on_cross, "cross_aisle", wh, inside);
        plan.node(&door_code, "door", wh, outside);
        cross.push((inside.0, on_cross.clone()));
        plan.edge(on_cross, door_code, Access::Floor);
    }

    cross.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cross: Vec<String> = cross.into_iter().map(|(_, code)| code).collect();
    plan.chain(&cross, Access::Floor);
}

fn add_yard(plan: &mut SitePlan) {
    let (min_x, max_x, min_y, max_y, r) = LOOP;

    let mut front: Vec<(f64, String)> = plan
        .nodes
        .iter()
        .filter(|node| node.kind == "road")
        .map(|node| (node.at.0, node.code.clone()))
        .collect();

    plan.node("RD-CONN", "road", None, (CONNECTOR_X, max_y));
    front.push((CONNECTOR_X, "RD-CONN".into()));

    let corners = [
        ("RD-NE-1", (max_x - r, max_y)),
        ("RD-NE-2", (max_x, max_y - r)),
        ("RD-SE-1", (max_x, min_y + r)),
        ("RD-SE-2", (max_x - r, min_y)),
        ("RD-SW-1", (min_x + r, min_y)),
        ("RD-SW-2", (min_x, min_y + r)),
        ("RD-NW-1", (min_x, max_y - r)),
        ("RD-NW-2", (min_x + r, max_y)),
    ];

    for (code, at) in corners {
        plan.node(code, "road", None, at);
    }

    front.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut ring = vec!["RD-NW-2".to_string()];
    ring.extend(front.into_iter().map(|(_, code)| code));
    ring.extend(corners.iter().map(|(code, _)| code.to_string()));
    plan.chain(&ring, Access::Road);

    plan.node("HW-W", "highway", None, (-70.0, HIGHWAY_Y));
    plan.node("HW-CONN", "highway", None, (CONNECTOR_X, HIGHWAY_Y));
    plan.node("HW-E", "highway", None, (70.0, HIGHWAY_Y));
    plan.chain(&["HW-W".into(), "HW-CONN".into(), "HW-E".into()], Access::Road);
    plan.edge("RD-CONN", "HW-CONN", Access::Road);

    let a_door = plan
        .nodes
        .iter()
        .find(|n| n.code == "A-DOOR")
        .map(|n| n.at.1)
        .unwrap_or(-3.0);
    plan.node("Y-MID-N", "yard", None, (-1.0, a_door));
    plan.node("Y-MID-S", "yard", None, (-1.0, -16.0));
    plan.node("Y-CHG", "yard", None, (11.0, -16.0));
    plan.node("CHG", "charger", None, (11.0, -21.5));

    plan.edge("A-DOOR", "Y-MID-N", Access::Floor);
    plan.edge("B-DOOR", "Y-MID-N", Access::Floor);
    plan.chain(&["Y-MID-N".into(), "Y-MID-S".into(), "C-DOOR".into()], Access::Floor);
    plan.chain(&["Y-MID-S".into(), "Y-CHG".into(), "CHG".into()], Access::Floor);

    plan.zone("CHG", "charging", "Carregadores", None, (9.5, -24.0, 12.5, -20.0));
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}
