//! Proving-ground harness for `fleet-topology`: runs the README quick-start workload
//! 20 times, asserting its checks every iteration, and prints a deterministic
//! iteration count plus measured wall time. Same count on every machine;
//! elapsed time is the measured part. See docs/THOR-PROVING-GROUND.md.
#![allow(unused_variables, unused_mut)]

use fleet_topology::{Capability, ConstraintRouter, DeviceType, Edge, FleetGraph, Node};

fn main() {
    let iterations: u64 = 20;
    let start = std::time::Instant::now();
    let mut count_checksum: u64 = 0;
    for i in 0..iterations {
        count_checksum += i + 1;
        let mut g = FleetGraph::new();
        for id in ["a", "b"] {
            g.add_node(Node {
                id: id.into(),
                device_type: DeviceType::Jetson,
                capability: Capability::Aware,
                constraints: vec![],
            });
        }
        g.add_edge(Edge {
            from: "a".into(),
            to: "b".into(),
            latency_us: 5,
            bandwidth_bps: 1_000,
            constraint_flow: true,
        });
        assert_eq!(g.betti1(), 0);
        let route = ConstraintRouter::new(&g).route("a", "b").unwrap();
        assert_eq!(route.total_latency_us, 5);
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "proving_ground crate=fleet-topology iterations={iterations} count_checksum={count_checksum} elapsed_ms={elapsed_ms:.3}"
    );
}
