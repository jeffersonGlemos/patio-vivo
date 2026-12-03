use app::support::motion::{Motion, Route};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    route: Route,
    speed: f64,
    samples: Vec<Sample>,
}

#[derive(Deserialize)]
struct Sample {
    t: f64,
    expect: Motion,
}

#[laravel::test]
fn routes_derive_the_same_states_as_the_shared_fixture() {
    let fixture: Fixture = serde_json::from_str(include_str!("fixtures/motion.json")).unwrap();

    for sample in fixture.samples {
        let actual = fixture.route.state_at(fixture.speed, sample.t);
        let expect = sample.expect;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;

        assert!(
            close(actual.x, expect.x)
                && close(actual.y, expect.y)
                && close(actual.heading, expect.heading)
                && close(actual.distance, expect.distance)
                && close(actual.progress, expect.progress)
                && close(actual.remaining_s, expect.remaining_s)
                && actual.phase == expect.phase
                && actual.stop == expect.stop,
            "t = {}: expected {expect:?}, got {actual:?}",
            sample.t
        );
    }
}

#[laravel::test]
fn a_route_without_length_or_stops_has_already_arrived() {
    let route = Route {
        path: vec![[3.0, 4.0]],
        stops: vec![],
        reversed: vec![],
    };

    let motion = route.state_at(1.5, 0.0);

    assert_eq!((motion.x, motion.y, motion.progress), (3.0, 4.0, 1.0));
}
