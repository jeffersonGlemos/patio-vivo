use laravel::console::{Console, command};

use laravel::db;
use laravel::time::Timestamp;

use crate::actions::dock_operations::{self, Operation, VisitRequest};
use crate::actions::missions::{self, Leg};
use crate::support::lang::{Locale, Text, trans};

/// Planeja uma missão para um veículo ou separador pela malha do pátio.
#[command("missions:dispatch")]
pub async fn dispatch(
    /// Código do ator, como TRK-101, FL-01 ou OP-01.
    actor: String,
    /// Nós a visitar em ordem, cada um com espera opcional em segundos: `D-02-BAY:600 HW-E`.
    #[arg(required = true)]
    stops: Vec<String>,
    /// Parte deste nó em vez da posição atual do ator.
    #[arg(long)]
    from: Option<String>,
    /// Para que serve a missão; aparece enquanto o ator se desloca.
    #[arg(long)]
    label: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let legs: Vec<Leg> = stops.iter().map(|stop| leg(stop, Text::key("stop.manual"))).collect();
    let label = label.map_or_else(|| Text::key("mission.manual"), Text::from);
    let code = missions::dispatch(&actor, from.as_deref(), &legs, "manual", label).await?;

    console.info(trans(
        Locale::app(),
        "console.dispatched",
        &[("mission", &code), ("actor", &actor)],
    ));

    Ok(())
}

/// Põe o pátio inteiro em movimento: separadores coletando, empilhadeiras reabastecendo os racks
/// e, por cima disso, visitas de caminhões às docas. Cada visita reserva a doca: o caminhão encosta
/// de ré na baia e uma empilhadeira só carrega ou descarrega pela porta enquanto ele está lá.
#[command("missions:demo")]
pub async fn demo(console: &mut Console) -> laravel::Result<()> {
    reset().await?;

    for (index, picker) in PICKERS.iter().enumerate() {
        let letter = if index % 2 == 0 { 'A' } else { 'B' };
        let legs: Vec<Leg> = (0..6)
            .flat_map(|round| {
                let picks = (0..3).map(move |pick| {
                    let aisle = 1 + (index + round + pick) % 4;
                    let bay = 1 + (index * 3 + round * 2 + pick * 3) % 5;
                    Leg::to(format!("{letter}-A{aisle:02}-B{bay:02}")).wait(12.0, Text::key("stop.collecting"))
                });
                picks.chain(std::iter::once(
                    Leg::to(format!("{letter}-PACK")).wait(40.0, Text::key("stop.packing")),
                ))
            })
            .collect();
        let code = missions::dispatch(picker, None, &legs, "pick", Text::key("mission.picking_rounds")).await?;
        console.line(format!("{code} {picker}"));
    }

    for (forklift, from, to) in REPLENISHMENT {
        let legs: Vec<Leg> = (0..6)
            .flat_map(|_| {
                [
                    Leg::to(from).wait(20.0, Text::key("stop.reserve_pickup")).picking_up(),
                    Leg::to(to).wait(15.0, Text::key("stop.replenish")).dropping_off(),
                ]
            })
            .collect();
        let code = missions::dispatch(forklift, None, &legs, "haul", Text::key("mission.replenishment")).await?;
        console.line(format!("{code} {forklift}"));
    }

    for (truck, entry, exit, visits) in TRUCKS {
        // Out of the bays first, so a truck waiting for its slot is not parked at someone else's dock.
        missions::dispatch(
            truck,
            None,
            &[Leg::to(entry)],
            "park",
            Text::key("mission.waiting_dock"),
        )
        .await?;

        for (dock, operation, pallets, cargo) in visits.iter() {
            let visit = dock_operations::book(VisitRequest {
                truck,
                dock,
                operation: *operation,
                pallets: *pallets,
                yard: &format!("{dock}-STG"),
                from: None,
                exit,
                cargo: Text::key(*cargo),
                purpose: "dock",
                order_id: None,
            })
            .await?;
            console.line(trans(
                Locale::app(),
                "console.visit",
                &[
                    ("truck", truck),
                    ("dock", dock),
                    ("mission", &visit.truck_mission),
                    ("forklift", &visit.forklift),
                    ("arrives", &minutes(laravel::now().timestamp(), visit.arrives_at)),
                    ("stays", &minutes(visit.arrives_at, visit.departs_at)),
                ],
            ));
        }
    }

    console.info(trans(Locale::app(), "console.yard_moving", &[]));

    Ok(())
}

/// Encerra o que o demo anterior deixou planejado, para as reservas de doca recomeçarem do zero.
async fn reset() -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    db::query!("DELETE FROM missions WHERE order_id IS NULL AND started_at > {now}")
        .delete()
        .await?;
    db::query!(
        "UPDATE missions SET cancelled_at = {now}, updated_at = now()
         WHERE order_id IS NULL AND cancelled_at IS NULL"
    )
    .update()
    .await?;
    db::query!("DELETE FROM dock_appointments WHERE order_id IS NULL")
        .delete()
        .await?;

    Ok(())
}

fn minutes(from: Timestamp, to: Timestamp) -> String {
    let seconds = (to.as_millisecond() - from.as_millisecond()).max(0) / 1000;
    format!("{} min {:02} s", seconds / 60, seconds % 60)
}

/// `NODE` or `NODE:SECONDS`. Trucks back into dock bays, so a bay is always reached in reverse.
fn leg(stop: &str, label: Text) -> Leg {
    let (node, dwell) = stop
        .split_once(':')
        .map_or((stop, 0.0), |(node, dwell)| (node, dwell.parse().unwrap_or(0.0)));
    let leg = Leg::to(node).wait(dwell, label);

    if node.ends_with("-BAY") { leg.reversing() } else { leg }
}

type Visits = &'static [(&'static str, Operation, u32, &'static str)];

/// Caminhão, entrada, saída e as docas que visita em sequência.
const TRUCKS: [(&str, &str, &str, Visits); 4] = [
    (
        "TRK-101",
        "HW-W",
        "HW-E",
        &[
            ("D-02", Operation::Loading, 8, "cargo.dry_goods"),
            ("D-05", Operation::Unloading, 6, "cargo.returns"),
        ],
    ),
    (
        "TRK-102",
        "HW-E",
        "HW-W",
        &[
            ("D-04", Operation::Unloading, 10, "cargo.supplies"),
            ("D-01", Operation::Loading, 6, "cargo.orders"),
        ],
    ),
    (
        "TRK-103",
        "HW-W",
        "HW-E",
        &[
            ("D-05", Operation::Loading, 9, "cargo.electronics"),
            ("D-03", Operation::Unloading, 7, "cargo.packaging"),
        ],
    ),
    (
        "TRK-104",
        "HW-E",
        "HW-W",
        &[
            ("D-01", Operation::Unloading, 8, "cargo.beverages"),
            ("D-06", Operation::Loading, 6, "cargo.chilled"),
        ],
    ),
];

/// Empilhadeiras que levam paletes da reserva para o picking enquanto não atendem uma doca.
const REPLENISHMENT: [(&str, &str, &str); 5] = [
    ("FL-01", "A-A02-B03", "A-A01-B05"),
    ("FL-02", "A-A04-B02", "A-A03-B01"),
    ("FL-03", "B-A01-B04", "B-A03-B02"),
    ("FL-04", "B-A04-B01", "B-A02-B05"),
    ("FL-05", "C-A02-B03", "C-A01-B02"),
];

const PICKERS: [&str; 8] = ["OP-01", "OP-02", "OP-03", "OP-04", "OP-05", "OP-06", "OP-07", "OP-08"];
