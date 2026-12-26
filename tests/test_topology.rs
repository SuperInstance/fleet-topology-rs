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
    // Star tree: 4 nodes, 3 edges, 1 component => β₁ = 3 - 4 + 1 = 0.
    // (Previously this test accidentally added every node and the a-b edge
    // twice, producing 8 nodes and 4 edges; it only passed because the old
    // `edges.len() >= nodes.len()` guard returned 0 for |E| < |V|, masking both
    // the malformed fixture and the betti1 bug.)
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
    g.add_edge(make_edge("a", "c", 50, 1_000_000, true));
    g.add_edge(make_edge("a", "d", 50, 1_000_000, true));
    assert_eq!(g.nodes().len(), 4);
    assert_eq!(g.edges().len(), 3);
    assert_eq!(g.betti1(), 0);
    assert!(g.find_cycles().unwrap().is_empty());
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
    let cycles = g.find_cycles().unwrap();
    // Strengthened from `!cycles.is_empty()`: a 4-ring has exactly one
    // elementary cycle of length 4 (the old weak assertion passed even when the
    // finder returned 6 entries).
    assert_eq!(cycles.len(), 1, "4-ring has exactly one elementary cycle");
    assert_eq!(cycles[0].len(), 4);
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
    assert!(report.all_even);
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

#[test]
fn test_find_cycles_triangle_is_single() {
    // Regression: a triangle is one elementary cycle. The previous
    // implementation also emitted spurious length-2 cycles ([a,b], [a,c],
    // [b,c]) and reported the triangle in both directions.
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "a", 10, 1_000_000, true));

    let cycles = g.find_cycles().unwrap();
    assert_eq!(cycles.len(), 1, "triangle must yield exactly 1 cycle");
    assert_eq!(cycles[0].len(), 3, "cycle must have 3 distinct nodes");
    // Canonical form starts at the minimum node.
    assert_eq!(cycles[0][0], "a");
    let mut sorted = cycles[0].clone();
    sorted.sort();
    assert_eq!(
        sorted,
        vec!["a".to_string(), "b".to_string(), "c".to_string()]
    );
}

#[test]
fn test_find_cycles_ring_is_single() {
    // Regression: a 4-ring produced 6 entries before (4 spurious 2-cycles plus
    // both traversal directions). It must be exactly 1 cycle of length 4.
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "d", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "a", 10, 1_000_000, true));

    let cycles = g.find_cycles().unwrap();
    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].len(), 4);
    assert!(
        cycles.iter().all(|c| c.len() >= 3),
        "no spurious short cycles"
    );
}

#[test]
fn test_find_cycles_tree_is_empty() {
    // A tree has β₁ = 0 and therefore no elementary cycles.
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("a", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("a", "d", 10, 1_000_000, true));
    assert!(g.find_cycles().unwrap().is_empty());
}

#[test]
fn test_find_cycles_complete_graph_k4() {
    // K4 has |E|=6, |V|=4, c=1 => β₁ = 3, and exactly 7 elementary cycles
    // (4 triangles + 3 quadrilaterals).
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    let ids = ["a", "b", "c", "d"];
    for i in 0..4 {
        for j in (i + 1)..4 {
            g.add_edge(make_edge(ids[i], ids[j], 10, 1_000_000, true));
        }
    }
    assert_eq!(g.betti1(), 3);
    let cycles = g.find_cycles().unwrap();
    assert_eq!(
        cycles.len(),
        7,
        "K4 has 7 elementary cycles (4 triangles + 3 quads)"
    );
    // No spurious short cycles, no malformed entries.
    assert!(cycles.iter().all(|c| c.len() >= 3 && c.len() <= 4));
}

#[test]
fn test_find_cycles_no_duplicates_across_directions() {
    // Two triangles sharing an edge (a "diamond" a-b-d-c-a with diagonal b-c).
    // Independent cycles: β₁ = 5 - 4 + 1 = 2. Elementary cycles: 3 (two
    // triangles a-b-c, b-c-d plus the outer 4-cycle a-b-d-c-a). Verify none are
    // duplicated by direction.
    let mut g = FleetGraph::new();
    for id in &["a", "b", "c", "d"] {
        g.add_node(make_node(id, DeviceType::Esp32, Capability::Raw, vec![]));
    }
    g.add_edge(make_edge("a", "b", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "d", 10, 1_000_000, true));
    g.add_edge(make_edge("d", "c", 10, 1_000_000, true));
    g.add_edge(make_edge("c", "a", 10, 1_000_000, true));
    g.add_edge(make_edge("b", "c", 10, 1_000_000, true)); // diagonal

    let cycles = g.find_cycles().unwrap();
    // Canonical-set size must equal the count (no duplicate keys).
    let canonical: std::collections::HashSet<Vec<String>> = cycles.iter().cloned().collect();
    assert_eq!(canonical.len(), cycles.len(), "duplicate cycles detected");
    assert_eq!(g.betti1(), 2);
}
