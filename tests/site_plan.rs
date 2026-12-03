use std::collections::{HashMap, HashSet, VecDeque};

use app::support::site_plan::{LEVEL_HEIGHT, plan, warehouses};

#[laravel::test]
fn every_edge_joins_known_nodes_and_codes_are_unique() {
    let plan = plan();
    let codes: HashSet<_> = plan.nodes.iter().map(|n| n.code.as_str()).collect();

    assert_eq!(codes.len(), plan.nodes.len());
    for edge in &plan.edges {
        assert!(codes.contains(edge.from.as_str()), "{}", edge.from);
        assert!(codes.contains(edge.to.as_str()), "{}", edge.to);
    }

    let locations: HashSet<_> = plan.slots.iter().map(|l| l.code.as_str()).collect();
    assert_eq!(locations.len(), plan.slots.len());
}

#[laravel::test]
fn every_location_is_reachable_on_foot_from_every_dock() {
    let plan = plan();
    let mut graph: HashMap<&str, Vec<&str>> = HashMap::new();

    for edge in plan.edges.iter().filter(|e| e.people) {
        graph.entry(&edge.from).or_default().push(&edge.to);
        graph.entry(&edge.to).or_default().push(&edge.from);
    }

    let mut seen = HashSet::from(["D-01-STG"]);
    let mut queue = VecDeque::from(["D-01-STG"]);
    while let Some(node) = queue.pop_front() {
        for next in graph.get(node).into_iter().flatten() {
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }

    for location in &plan.slots {
        assert!(seen.contains(location.node.as_str()), "{}", location.code);
    }
    assert!(seen.contains("D-06-STG") && seen.contains("CHG"));
}

#[laravel::test]
fn racks_stay_inside_their_building() {
    let plan = plan();

    for spec in warehouses() {
        let slots: Vec<_> = plan.slots.iter().filter(|l| l.warehouse == spec.code).collect();
        assert!(!slots.is_empty());

        for slot in slots {
            assert!(slot.at.0 > spec.west() && slot.at.0 < spec.east(), "{}", slot.code);
            assert!(slot.at.1 > spec.back() && slot.at.1 < spec.front(), "{}", slot.code);
            assert!(slot.z + LEVEL_HEIGHT < spec.size.1, "{}", slot.code);
        }
    }
}
