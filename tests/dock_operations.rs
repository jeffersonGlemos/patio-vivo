use app::actions::dock_operations::{self, Operation, VisitRequest};
use app::repositories::missions as plans;
use app::seeders;
use app::support::motion::Load;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn request<'a>(truck: &'a str, dock: &'a str, operation: Operation) -> VisitRequest<'a> {
    VisitRequest {
        truck,
        dock,
        operation,
        pallets: 3,
        yard: if dock == "D-02" { "D-02-STG" } else { "D-04-STG" },
        from: Some("HW-W"),
        exit: "HW-E",
        cargo: "teste".into(),
        purpose: "dock",
        order_id: None,
    }
}

fn seconds(at: Timestamp) -> f64 {
    at.as_millisecond() as f64 / 1000.0
}

#[laravel::test]
async fn the_forklift_only_works_the_door_while_the_truck_is_at_the_bay(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;

    let visit = dock_operations::book(request("TRK-101", "D-02", Operation::Loading)).await?;

    let far = Timestamp::from_millisecond(visit.departs_at.as_millisecond() + 3_600_000).unwrap();
    let truck = plans::actor_at("TRK-101", far)
        .await?
        .and_then(|plan| plan.mission)
        .expect("truck");
    let forklift = plans::actor_at(&visit.forklift, far)
        .await?
        .and_then(|plan| plan.mission)
        .expect("forklift");

    let bay = &truck.route.stops[0];
    assert_eq!(bay.node.as_deref(), Some("D-02-BAY"));
    let (arrive, depart) = truck.route.stop_window(truck.speed_mps, 0).unwrap();
    let (arrive, depart) = (seconds(truck.at(arrive)), seconds(truck.at(depart)));
    assert_eq!(arrive, seconds(visit.arrives_at));
    assert_eq!(depart, seconds(visit.departs_at));

    let doors: Vec<usize> = forklift
        .route
        .stops
        .iter()
        .enumerate()
        .filter(|(_, stop)| stop.node.as_deref() == Some("D-02-DOOR"))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(doors.len(), 3);
    for index in doors {
        let (reach, leave) = forklift.route.stop_window(forklift.speed_mps, index).unwrap();
        assert!(
            seconds(forklift.at(reach)) >= arrive,
            "the forklift reaches the door before the truck"
        );
        assert!(
            seconds(forklift.at(leave)) <= depart,
            "the truck leaves before the forklift is done"
        );
        assert_eq!(forklift.route.stops[index].load, Some(Load::DropOff));
    }

    Ok(())
}

#[laravel::test]
async fn a_second_truck_waits_for_the_bay_to_clear(app: Application) -> laravel::Result<()> {
    app.seed(seeders::warehouse).await;

    let first = dock_operations::book(request("TRK-101", "D-02", Operation::Loading)).await?;
    let second = dock_operations::book(request("TRK-102", "D-02", Operation::Unloading)).await?;

    assert!(second.arrives_at >= first.departs_at);

    Ok(())
}
