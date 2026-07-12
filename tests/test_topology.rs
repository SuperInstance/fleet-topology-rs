use fleet_topology::*;

fn make_node(id: &str, dtype: DeviceType, cap: Capability, constraints: Vec<&str>) -> Node {
    Node {
        id: id.to_string(),
        device_type: dtype,
        capability: cap,
        constraints: constraints.into_iter().map(|s| s.to_string()).collect(),
    }
}

fn make_edge(from: &str, to: &str, latency: u64, bw: u64, cf: bool) -> Edge {
    Edge {
        from: from.to_string(),
        to: to.to_string(),
        latency_us: latency,
        bandwidth_bps: bw,
        constraint_flow: cf,
    }
}

#[test]
fn test_graph_creation() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 100, 1_000_000, true));
    assert_eq!(g.nodes().len(), 2);
    assert_eq!(g.edges().len(), 1);
}

#[test]
fn test_betti_tree_is_zero() {
    // Tree: 4 nodes, 3 edges, 1 component => β₁ = 3 - 4 + 1 = 0
    let mut g = FleetGraph::new();
    g.add_node(make_node(
        "a",
        DeviceType::Gateway,
        Capability::Commander,
        vec![],
    ));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node(
        "d",
        DeviceType::SensorArray,
        Capability::Aware,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 50, 1_000_000, true));
    g.add_node(make_node(
        "a",
        DeviceType::Gateway,
        Capability::Commander,
        vec![],
    ));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node(
        "d",
        DeviceType::SensorArray,
        Capability::Aware,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 50, 1_000_000, true));
    g.add_edge(make_edge("a", "c", 50, 1_000_000, true));
    g.add_edge(make_edge("a", "d", 50, 1_000_000, true));
    assert_eq!(g.betti1(), 0);
}

#[test]
fn test_betti_ring_is_one() {
    // Ring: 4 nodes, 4 edges, 1 component => β₁ = 4 - 4 + 1 = 1
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "d", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "a", 10, 1_000_000, true));
    assert_eq!(g.betti1(), 1);
}

#[test]
fn test_cycle_detection_ring() {
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "d", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "a", 10, 1_000_000, true));
    let cycles = g.find_cycles();
    assert!(!cycles.is_empty(), "ring should have at least 1 cycle");
}

#[test]
fn test_path_finding() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_node(make_node(
        "c",
        DeviceType::Fpga,
        Capability::Enforcing,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));

    let path = g.find_path("a", "c").unwrap();
    assert_eq!(path[0], "a");
    assert_eq!(path[path.len() - 1], "c");
}

#[test]
fn test_path_not_found() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    assert!(g.find_path("a", "b").is_none());
}

#[test]
fn test_holonomy_verification() {
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    // 4 constraint_flow edges in cycle => even => consistent
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "d", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "a", 10, 1_000_000, true));

    let verifier = HolonomyVerifier::new(&g);
    let report = verifier.verify_all();
    assert!(report.all_consistent);
    assert_eq!(report.betti1, 1);
}

#[test]
fn test_constraint_routing() {
    let mut g = FleetGraph::new();
    g.add_node(make_node(
        "a",
        DeviceType::Gateway,
        Capability::Commander,
        vec![],
    ));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    // a->b has constraint_flow, b->c does not
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, false));

    let router = ConstraintRouter::new(&g);
    // Can route a->b via constraint edge
    assert!(router.route("a", "b").is_some());
    // Cannot route a->c because b->c lacks constraint_flow
    assert!(router.route("a", "c").is_none());
}

#[test]
fn test_constraint_neighborhood() {
    let mut g = FleetGraph::new();
    g.add_node(make_node(
        "a",
        DeviceType::Gateway,
        Capability::Commander,
        vec![],
    ));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, false));

    let router = ConstraintRouter::new(&g);
    let neighbors = router.constraint_neighborhood("a");
    assert!(neighbors.contains(&"a".to_string()));
    assert!(neighbors.contains(&"b".to_string()));
    assert!(!neighbors.contains(&"c".to_string()));
}

#[test]
fn test_connected_components() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    // c is isolated
    assert!(!g.is_connected());
}

#[test]
fn test_connected_graph() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    assert!(g.is_connected());
}

#[test]
fn test_neighbors() {
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_node(make_node(
        "c",
        DeviceType::Fpga,
        Capability::Enforcing,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("a", "c", 10, 1_000_000, true));

    let neighbors = g.neighbors("a");
    assert_eq!(neighbors.len(), 2);
}

#[test]
fn test_constraint_reach() {
    let mut g = FleetGraph::new();
    g.add_node(make_node(
        "a",
        DeviceType::Gateway,
        Capability::Commander,
        vec!["c1"],
    ));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));

    let reachable = g.constraint_reach("c1");
    assert_eq!(reachable.len(), 3); // a, b, c all reachable
}

#[test]
fn test_serialization_roundtrip() {
    let mut g = FleetGraph::new();
    g.add_node(make_node(
        "a",
        DeviceType::Esp32,
        Capability::Raw,
        vec!["c1"],
    ));
    g.add_node(make_node(
        "b",
        DeviceType::Jetson,
        Capability::Aware,
        vec![],
    ));
    g.add_edge(make_edge("a", "b", 100, 1_000_000, true));

    let json = serde_json::to_string(&g).unwrap();
    let g2: FleetGraph = serde_json::from_str(&json).unwrap();
    assert_eq!(g.nodes().len(), g2.nodes().len());
    assert_eq!(g.edges().len(), g2.edges().len());
}

#[test]
fn test_betti1_ring_with_isolated_nodes() {
    // Regression: a small cyclic component plus isolated nodes has |E| < |V|.
    // 3-node ring (one independent cycle) + two isolated nodes.
    // |E|=3, |V|=5, c=3 => β₁ = 3 - 5 + 3 = 1.
    // The previous `if edges.len() >= nodes.len()` guard returned 0 here.
    let mut g = FleetGraph::new();
    g.add_node(make_node("a", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("b", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("c", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("d", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_node(make_node("e", DeviceType::Esp32, Capability::Raw, vec![]));
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "a", 10, 1_000_000, true));
    assert_eq!(g.betti1(), 1);
}

#[test]
fn test_betti1_two_rings() {
    // Two disjoint rings of 3 nodes each: 6 nodes, 6 edges, 2 components.
    // β₁ = 6 - 6 + 2 = 2.
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d", "e", "f"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "a", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "e", 10, 1_000_000, true));
    g.add_edge(make_edge("e", "f", 10, 1_000_000, true));
    g.add_edge(make_edge("f", "d", 10, 1_000_000, true));
    assert_eq!(g.betti1(), 2);
}
