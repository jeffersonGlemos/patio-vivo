use std::collections::HashMap;

use laravel::db::{self, seeder};
use laravel::model::create;

use crate::models::{Product, ProductStorage, Vehicle, VehicleType, WarehouseKind, Worker, WorkerRole};
use crate::support::site_plan::{self, SitePlan, Slot, WarehouseSpec};

/// The Riverside site: buildings, routable network, geofences, catalog, stock and fleet.
#[seeder]
pub async fn warehouse() -> laravel::Result<()> {
    db::query!(
        "TRUNCATE stock_movements, stock, locations, docks, zones, yard_edges, vehicles, workers,
         yard_nodes, products, warehouses RESTART IDENTITY CASCADE"
    )
    .statement()
    .await?;

    let plan = site_plan::plan();

    for spec in site_plan::warehouses() {
        insert_warehouse(&spec).await?;
    }
    insert_network(&plan).await?;
    insert_zones_and_docks(&plan).await?;
    insert_slots(&plan).await?;

    let products = insert_products().await?;
    stock_slots(&plan, &products).await?;
    insert_fleet().await?;

    Ok(())
}

async fn insert_warehouse(spec: &WarehouseSpec) -> laravel::Result<()> {
    let (code, name, kind) = (spec.code, spec.name, spec.kind);
    let (min_c, max_c) = spec.temperature.unzip();
    let height = spec.size.1;
    let (west, back, east, front) = (spec.west(), spec.back(), spec.east(), spec.front());

    db::query!(
        "INSERT INTO warehouses (code, name, kind, temp_min_c, temp_max_c, height_m, footprint, created_at, updated_at)
         VALUES ({code}, {name}, {kind}, {min_c}, {max_c}, {height},
                 ST_MakeEnvelope({west}, {back}, {east}, {front}), now(), now())"
    )
    .insert()
    .await?;

    Ok(())
}

async fn insert_network(plan: &SitePlan) -> laravel::Result<()> {
    for node in &plan.nodes {
        let (code, kind, warehouse) = (&node.code, node.kind, node.warehouse);
        let (x, y) = node.at;

        db::query!(
            "INSERT INTO yard_nodes (code, kind, warehouse_id, geom)
             VALUES ({code}, {kind}, (SELECT id FROM warehouses WHERE code = {warehouse}), ST_MakePoint({x}, {y}))"
        )
        .insert()
        .await?;
    }

    for edge in &plan.edges {
        let (from, to) = (&edge.from, &edge.to);
        let (trucks, forklifts, people) = (edge.trucks, edge.forklifts, edge.people);

        db::query!(
            "INSERT INTO yard_edges (source, target, cost, reverse_cost, allows_trucks, allows_forklifts, allows_people, geom)
             SELECT a.id, b.id, ST_Distance(a.geom, b.geom), ST_Distance(a.geom, b.geom),
                    {trucks}, {forklifts}, {people}, ST_MakeLine(a.geom, b.geom)
             FROM yard_nodes a, yard_nodes b WHERE a.code = {from} AND b.code = {to}"
        )
        .insert()
        .await?;
    }

    Ok(())
}

async fn insert_zones_and_docks(plan: &SitePlan) -> laravel::Result<()> {
    for zone in &plan.zones {
        let (code, kind, name, warehouse) = (&zone.code, zone.kind, &zone.name, zone.warehouse);
        let (min_x, min_y, max_x, max_y) = zone.rect;

        db::query!(
            "INSERT INTO zones (code, kind, name, warehouse_id, geom)
             VALUES ({code}, {kind}, {name}, (SELECT id FROM warehouses WHERE code = {warehouse}),
                     ST_MakeEnvelope({min_x}, {min_y}, {max_x}, {max_y}))"
        )
        .insert()
        .await?;
    }

    for dock in &plan.docks {
        let (code, name, warehouse) = (dock.code, &dock.name, dock.warehouse);
        let (x, y) = dock.door;

        db::query!(
            "INSERT INTO docks (code, name, warehouse_id, door, created_at, updated_at)
             VALUES ({code}, {name}, (SELECT id FROM warehouses WHERE code = {warehouse}), ST_MakePoint({x}, {y}), now(), now())"
        )
        .insert()
        .await?;
    }

    Ok(())
}

async fn insert_slots(plan: &SitePlan) -> laravel::Result<()> {
    for slot in &plan.slots {
        let (code, warehouse, kind, node) = (&slot.code, slot.warehouse, slot.kind, &slot.node);
        let (aisle, bay, level, side) = (slot.aisle, slot.bay, slot.level, slot.side.to_string());
        let (x, y, z) = (slot.at.0, slot.at.1, slot.z);
        let max_weight_kg = if slot.kind == "picking" { 350.0 } else { 1000.0 };

        db::query!(
            "INSERT INTO locations (code, warehouse_id, aisle, side, bay, level, kind, width_cm, height_cm, depth_cm,
                                    max_weight_kg, node_id, geom, created_at, updated_at)
             VALUES ({code}, (SELECT id FROM warehouses WHERE code = {warehouse}), {aisle}, {side}, {bay}, {level}, {kind},
                     95, 105, 100, {max_weight_kg}, (SELECT id FROM yard_nodes WHERE code = {node}),
                     ST_MakePoint({x}, {y}, {z}), now(), now())"
        )
        .insert()
        .await?;
    }

    Ok(())
}

async fn insert_products() -> laravel::Result<Vec<Product>> {
    let mut products = Vec::with_capacity(CATALOG.len());

    for &(sku, name, category, (width_cm, height_cm, depth_cm), weight_kg) in CATALOG {
        let storage = if CHILLED.contains(&category) {
            ProductStorage::Chilled
        } else {
            ProductStorage::Ambient
        };

        products.push(
            create!(Product {
                sku,
                name,
                category,
                width_cm,
                height_cm,
                depth_cm,
                weight_kg,
                storage
            })
            .await?,
        );
    }

    Ok(products)
}

/// Each bay column holds one SKU (pick face below, reserve pallets above), and some slots stay
/// empty so the occupancy view has gaps to show...
async fn stock_slots(plan: &SitePlan, products: &[Product]) -> laravel::Result<()> {
    let mut random = Lcg(2611);
    let warehouses: HashMap<_, _> = site_plan::warehouses().into_iter().map(|w| (w.code, w)).collect();

    for (index, slot) in plan.slots.iter().enumerate() {
        let spec = &warehouses[slot.warehouse];
        let stocked = random.next() > if slot.kind == "picking" { 0.06 } else { 0.22 };
        let Some(product) = product_for(slot, spec, products) else {
            continue;
        };
        if !stocked {
            continue;
        }

        let fill = if slot.kind == "picking" {
            0.3 + random.next() * 0.65
        } else {
            0.6 + random.next() * 0.35
        };
        let max_weight = if slot.kind == "picking" { 350.0 } else { 1000.0 };
        let by_volume = 0.95 * 1.05 * 1.0 * fill / product.volume_m3();
        let by_weight = max_weight * 0.9 / product.weight_kg;
        let quantity = by_volume.min(by_weight).floor() as i32;
        if quantity == 0 {
            continue;
        }

        let (code, product_id) = (&slot.code, product.id as i64);
        let lot = format!("L{}-{:03}", 2609 + index % 3, index % 997);
        let expires_in = (product.storage == ProductStorage::Chilled
            || PERISHABLE.contains(&product.category.as_str()))
        .then(|| 12 + (random.next() * 170.0) as i32);

        db::query!(
            "INSERT INTO stock (location_id, product_id, lot, expires_on, quantity, created_at, updated_at)
             VALUES ((SELECT id FROM locations WHERE code = {code}), {product_id}, {lot},
                     CURRENT_DATE + {expires_in}::int, {quantity}, now(), now())"
        )
        .insert()
        .await?;
    }

    db::query!(
        "INSERT INTO stock_movements (product_id, lot, to_location_id, quantity, reason, reference)
         SELECT product_id, lot, location_id, quantity, 'inventory_count', 'INV-0001' FROM stock"
    )
    .insert()
    .await?;

    Ok(())
}

fn product_for<'a>(slot: &Slot, spec: &WarehouseSpec, products: &'a [Product]) -> Option<&'a Product> {
    let categories: &[&str] = match (spec.kind, spec.code) {
        (WarehouseKind::Cold, _) => CHILLED,
        (_, "WH-A") => &["Bebidas", "Mercearia", "Limpeza", "Pet"],
        _ => &["Higiene", "Eletrônicos", "Utilidades", "Ferramentas"],
    };
    let candidates: Vec<_> = products
        .iter()
        .filter(|p| categories.contains(&p.category.as_str()))
        .collect();
    let column = ((slot.aisle - 1) * 40 + (slot.bay - 1) * 2 + i32::from(slot.side == 'D')) as usize;

    candidates.get(column % candidates.len().max(1)).copied()
}

async fn insert_fleet() -> laravel::Result<()> {
    let charger = node_id("CHG").await?;

    for (code, name, plate, carrier) in TRUCKS {
        create!(Vehicle {
            code,
            vehicle_type: VehicleType::Truck,
            name,
            plate: Some(plate),
            carrier: Some(carrier),
            max_speed_mps: 6.0,
            capacity_kg: 24000.0,
            home_node_id: None::<u64>,
        })
        .await?;
    }

    for number in 1..=6 {
        create!(Vehicle {
            code: format!("FL-{number:02}"),
            vehicle_type: VehicleType::Forklift,
            name: format!("Empilhadeira {number:02}"),
            plate: None::<String>,
            carrier: None::<String>,
            max_speed_mps: 2.5,
            capacity_kg: 2500.0,
            home_node_id: charger,
        })
        .await?;
    }

    for (index, (name, role)) in WORKERS.iter().enumerate() {
        let home = match role {
            WorkerRole::Picker if index % 2 == 0 => node_id("A-PACK").await?,
            WorkerRole::Picker => node_id("B-PACK").await?,
            WorkerRole::ForkliftOperator => charger,
            WorkerRole::Driver => None,
        };

        create!(Worker {
            code: format!("OP-{:02}", index + 1),
            name: *name,
            role: *role,
            home_node_id: home
        })
        .await?;
    }

    Ok(())
}

async fn node_id(code: &str) -> laravel::Result<Option<u64>> {
    let id = db::query!("SELECT id FROM yard_nodes WHERE code = {code}")
        .scalar::<i64>()
        .await?;

    Ok(id.map(|id| id as u64))
}

/// Deterministic, so every fresh seed produces the same warehouse...
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

const CHILLED: &[&str] = &["Laticínios", "Frios", "Hortifruti"];
const PERISHABLE: &[&str] = &["Bebidas", "Mercearia", "Pet"];

const TRUCKS: [(&str, &str, &str, &str); 4] = [
    ("TRK-101", "Scania R450", "RIO2A18", "Transportes Andrade"),
    ("TRK-102", "Volvo FH 540", "QRT4F56", "Rodonorte Cargas"),
    ("TRK-103", "Mercedes Actros", "BRA2E19", "Expresso Serra Azul"),
    ("TRK-104", "DAF XF 480", "LGN7C32", "LogNorte"),
];

const WORKERS: [(&str, WorkerRole); 18] = [
    ("Ana Souza", WorkerRole::Picker),
    ("Bruno Lima", WorkerRole::Picker),
    ("Carla Mendes", WorkerRole::Picker),
    ("Diego Rocha", WorkerRole::Picker),
    ("Elisa Nunes", WorkerRole::Picker),
    ("Fábio Costa", WorkerRole::Picker),
    ("Gabriela Alves", WorkerRole::Picker),
    ("Heitor Ramos", WorkerRole::Picker),
    ("Igor Teixeira", WorkerRole::ForkliftOperator),
    ("Júlia Barros", WorkerRole::ForkliftOperator),
    ("Kléber Dias", WorkerRole::ForkliftOperator),
    ("Larissa Freitas", WorkerRole::ForkliftOperator),
    ("Marcos Pinto", WorkerRole::ForkliftOperator),
    ("Natália Gomes", WorkerRole::ForkliftOperator),
    ("Otávio Cardoso", WorkerRole::Driver),
    ("Patrícia Moura", WorkerRole::Driver),
    ("Renato Campos", WorkerRole::Driver),
    ("Sílvia Araújo", WorkerRole::Driver),
];

/// SKU, name, category, box dimensions in cm (width, height, depth) and gross weight in kg.
type CatalogEntry = (&'static str, &'static str, &'static str, (f64, f64, f64), f64);

const CATALOG: &[CatalogEntry] = &[
    (
        "BEB-1001",
        "Água mineral 500 ml (fardo 12)",
        "Bebidas",
        (27.0, 21.0, 20.0),
        6.3,
    ),
    (
        "BEB-1002",
        "Refrigerante cola 2 L (fardo 6)",
        "Bebidas",
        (33.0, 33.0, 22.0),
        12.6,
    ),
    (
        "BEB-1003",
        "Suco de uva integral 1 L (cx 12)",
        "Bebidas",
        (32.0, 25.0, 24.0),
        13.2,
    ),
    (
        "BEB-1004",
        "Café torrado 500 g (cx 20)",
        "Bebidas",
        (40.0, 25.0, 30.0),
        10.5,
    ),
    (
        "BEB-1005",
        "Chá mate 1,5 L (fardo 6)",
        "Bebidas",
        (30.0, 31.0, 20.0),
        9.4,
    ),
    (
        "BEB-1006",
        "Energético 473 ml (cx 24)",
        "Bebidas",
        (40.0, 17.0, 27.0),
        12.0,
    ),
    (
        "MER-2001",
        "Arroz tipo 1 5 kg (fardo 6)",
        "Mercearia",
        (45.0, 30.0, 35.0),
        30.4,
    ),
    (
        "MER-2002",
        "Feijão carioca 1 kg (fardo 10)",
        "Mercearia",
        (40.0, 20.0, 25.0),
        10.2,
    ),
    (
        "MER-2003",
        "Óleo de soja 900 ml (cx 20)",
        "Mercearia",
        (40.0, 26.0, 31.0),
        18.6,
    ),
    (
        "MER-2004",
        "Macarrão espaguete 500 g (cx 24)",
        "Mercearia",
        (42.0, 20.0, 30.0),
        12.3,
    ),
    (
        "MER-2005",
        "Açúcar refinado 1 kg (fardo 10)",
        "Mercearia",
        (38.0, 18.0, 26.0),
        10.1,
    ),
    (
        "MER-2006",
        "Farinha de trigo 1 kg (fardo 10)",
        "Mercearia",
        (38.0, 20.0, 26.0),
        10.1,
    ),
    (
        "MER-2007",
        "Molho de tomate 340 g (cx 24)",
        "Mercearia",
        (36.0, 14.0, 24.0),
        8.6,
    ),
    (
        "MER-2008",
        "Biscoito cream cracker (cx 40)",
        "Mercearia",
        (50.0, 30.0, 35.0),
        8.4,
    ),
    (
        "LIM-3001",
        "Detergente neutro 500 ml (cx 24)",
        "Limpeza",
        (38.0, 22.0, 26.0),
        12.8,
    ),
    (
        "LIM-3002",
        "Sabão em pó 1,6 kg (cx 9)",
        "Limpeza",
        (45.0, 30.0, 25.0),
        14.9,
    ),
    (
        "LIM-3003",
        "Água sanitária 2 L (cx 6)",
        "Limpeza",
        (30.0, 30.0, 20.0),
        12.5,
    ),
    (
        "LIM-3004",
        "Desinfetante lavanda 2 L (cx 6)",
        "Limpeza",
        (30.0, 30.0, 20.0),
        12.4,
    ),
    (
        "LIM-3005",
        "Esponja multiuso (cx 60)",
        "Limpeza",
        (40.0, 25.0, 30.0),
        2.1,
    ),
    (
        "LIM-3006",
        "Papel toalha (fardo 12)",
        "Limpeza",
        (45.0, 42.0, 23.0),
        3.6,
    ),
    ("PET-4001", "Ração cães adultos 15 kg", "Pet", (60.0, 12.0, 40.0), 15.2),
    ("PET-4002", "Ração gatos 10 kg", "Pet", (55.0, 11.0, 38.0), 10.2),
    (
        "PET-4003",
        "Areia higiênica 4 kg (fardo 4)",
        "Pet",
        (40.0, 30.0, 25.0),
        16.3,
    ),
    (
        "PET-4004",
        "Petisco bifinho 65 g (cx 30)",
        "Pet",
        (35.0, 20.0, 25.0),
        2.2,
    ),
    (
        "HIG-5001",
        "Papel higiênico folha dupla (fardo 64)",
        "Higiene",
        (50.0, 45.0, 40.0),
        6.8,
    ),
    (
        "HIG-5002",
        "Creme dental 90 g (cx 72)",
        "Higiene",
        (40.0, 20.0, 30.0),
        7.5,
    ),
    (
        "HIG-5003",
        "Sabonete em barra 85 g (cx 96)",
        "Higiene",
        (40.0, 18.0, 30.0),
        8.6,
    ),
    ("HIG-5004", "Xampu 350 ml (cx 24)", "Higiene", (34.0, 24.0, 26.0), 9.4),
    (
        "HIG-5005",
        "Desodorante aerosol 150 ml (cx 48)",
        "Higiene",
        (36.0, 20.0, 28.0),
        6.2,
    ),
    (
        "HIG-5006",
        "Fralda infantil G (fardo 4)",
        "Higiene",
        (50.0, 40.0, 30.0),
        6.6,
    ),
    (
        "HIG-5007",
        "Absorvente noturno (cx 48)",
        "Higiene",
        (40.0, 30.0, 30.0),
        3.4,
    ),
    (
        "ELE-6001",
        "Fone Bluetooth (cx 20)",
        "Eletrônicos",
        (40.0, 25.0, 30.0),
        4.1,
    ),
    (
        "ELE-6002",
        "Carregador USB-C 20 W (cx 50)",
        "Eletrônicos",
        (35.0, 20.0, 25.0),
        4.6,
    ),
    (
        "ELE-6003",
        "Lâmpada LED 9 W (cx 100)",
        "Eletrônicos",
        (45.0, 25.0, 30.0),
        5.2,
    ),
    ("ELE-6004", "Smart TV 50\"", "Eletrônicos", (124.0, 78.0, 15.0), 16.5),
    ("ELE-6005", "Micro-ondas 20 L", "Eletrônicos", (50.0, 32.0, 40.0), 11.8),
    ("ELE-6006", "Air fryer 4 L", "Eletrônicos", (38.0, 38.0, 32.0), 5.9),
    (
        "ELE-6007",
        "Ventilador de mesa 40 cm",
        "Eletrônicos",
        (45.0, 22.0, 45.0),
        3.4,
    ),
    (
        "UTI-7001",
        "Jogo de panelas antiaderente 5 pç",
        "Utilidades",
        (48.0, 26.0, 30.0),
        7.2,
    ),
    (
        "UTI-7002",
        "Garrafa térmica 1 L (cx 12)",
        "Utilidades",
        (40.0, 32.0, 30.0),
        6.8,
    ),
    (
        "UTI-7003",
        "Pote hermético 1,5 L (cx 24)",
        "Utilidades",
        (45.0, 30.0, 35.0),
        4.9,
    ),
    (
        "UTI-7004",
        "Toalha de banho (fardo 10)",
        "Utilidades",
        (45.0, 25.0, 35.0),
        5.5,
    ),
    (
        "UTI-7005",
        "Cadeira plástica empilhável (pct 4)",
        "Utilidades",
        (55.0, 90.0, 55.0),
        9.6,
    ),
    (
        "FER-8001",
        "Furadeira de impacto 650 W",
        "Ferramentas",
        (35.0, 10.0, 28.0),
        2.6,
    ),
    (
        "FER-8002",
        "Jogo de chaves combinadas 12 pç",
        "Ferramentas",
        (30.0, 6.0, 20.0),
        2.2,
    ),
    (
        "FER-8003",
        "Parafuso sextavado 1/4\" (cx 500)",
        "Ferramentas",
        (20.0, 12.0, 15.0),
        9.8,
    ),
    (
        "FER-8004",
        "Fita isolante 20 m (cx 100)",
        "Ferramentas",
        (30.0, 20.0, 20.0),
        4.0,
    ),
    (
        "FER-8005",
        "Extensão elétrica 10 m (cx 10)",
        "Ferramentas",
        (40.0, 25.0, 30.0),
        7.1,
    ),
    (
        "LAT-9001",
        "Leite UHT integral 1 L (cx 12)",
        "Laticínios",
        (32.0, 20.0, 24.0),
        12.4,
    ),
    (
        "LAT-9002",
        "Iogurte natural 170 g (cx 24)",
        "Laticínios",
        (30.0, 10.0, 22.0),
        4.3,
    ),
    (
        "LAT-9003",
        "Queijo muçarela 1 kg (cx 10)",
        "Laticínios",
        (40.0, 12.0, 30.0),
        10.4,
    ),
    (
        "LAT-9004",
        "Manteiga 200 g (cx 40)",
        "Laticínios",
        (35.0, 12.0, 25.0),
        8.3,
    ),
    (
        "LAT-9005",
        "Requeijão cremoso 200 g (cx 24)",
        "Laticínios",
        (32.0, 10.0, 22.0),
        5.2,
    ),
    (
        "FRI-9101",
        "Presunto cozido 3,5 kg (cx 4)",
        "Frios",
        (40.0, 14.0, 30.0),
        14.3,
    ),
    ("FRI-9102", "Salsicha 3 kg (cx 6)", "Frios", (40.0, 15.0, 30.0), 18.3),
    (
        "FRI-9103",
        "Peito de peru 2,5 kg (cx 4)",
        "Frios",
        (38.0, 14.0, 28.0),
        10.2,
    ),
    (
        "FRI-9104",
        "Linguiça toscana 5 kg (cx 2)",
        "Frios",
        (40.0, 15.0, 30.0),
        10.3,
    ),
    (
        "HOR-9201",
        "Alface hidropônica (cx 24)",
        "Hortifruti",
        (50.0, 25.0, 35.0),
        4.1,
    ),
    (
        "HOR-9202",
        "Tomate italiano 20 kg (cx)",
        "Hortifruti",
        (50.0, 25.0, 35.0),
        20.5,
    ),
    (
        "HOR-9203",
        "Morango 250 g (cx 20)",
        "Hortifruti",
        (40.0, 12.0, 30.0),
        5.3,
    ),
];
