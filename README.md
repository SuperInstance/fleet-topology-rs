# fleet-topology — Fleet Network Topology with Constraint-Aware Routing

Which devices know which. How constraints propagate. Where the cycles are.

## What It Does
- Fleet graph: nodes (devices) + edges (communication links)
- Betti number β₁: counts independent cycles
- Cycle listing: all elementary cycles, or an error when there are too many
- Constraint routing: lowest latency over constraint-capable edges only
- Parity check: does every cycle have an even number of constraint links?
  It is not a holonomy or Kawasaki check.

```rust
use fleet_topology::{Capability, ConstraintRouter, DeviceType, Edge, FleetGraph, Node};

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
```

## The Math
- β₁ = |E| - |V| + c (Euler characteristic; c = connected components)
- Tree topology: β₁ = 0, no cycles, trivially consistent
- Ring topology: β₁ = 1, one cycle
- Complete graph: β₁ = N(N-1)/2 - N + 1, many cycles, high redundancy

## Use Cases
- Fleet device discovery and topology mapping
- Constraint propagation planning
- Latency-aware routing

## Composable With
- fleet-proto-rs: device and constraint types
- fleet-raid5: security audit uses topology for spatial parity
- fold-compression: fold groups operate on topology edges
- physics-clock: temporal inference uses edge latency

## Install
```sh
cargo add fleet-topology
```

## Version history
See crates.io. Changes are in `CHANGELOG.md`.

## Installation

```toml
[dependencies]
fleet-topology = "0.2"
```

## Example

See [`examples/basic.rs`](examples/basic.rs) for the smallest working use:

```sh
cargo run --example basic
```

## Limitations

This is a 0.x research-grade crate: the API may change between minor versions, and it has not been independently audited. Where results are numerical, they are computed in floating point with tolerances, so validate against your own references before relying on them in production.

## Links

- API docs: https://docs.rs/fleet-topology
- crates.io: https://crates.io/crates/fleet-topology

## License
MIT (see `LICENSE`). The manifest `license` field is `MIT`.
