# fleet-topology — Fleet Network Topology with Constraint-Aware Routing

Which devices know which. How constraints propagate. Where cycles need holonomy checks.

## What It Does
- Fleet graph: nodes (devices) + edges (communication links)
- Betti number β₁: counts independent cycles (holonomy checks needed)
- Cycle detection: find all elementary cycles for Kawasaki-condition verification
- Constraint routing: messages follow constraint-capable edges only
- Holonomy verification: cycle check that all independent loops are consistent

## The Math
- β₁ = |E| - |V| + c (Euler characteristic; c = connected components)
- Tree topology: β₁ = 0, no cycles, trivially consistent
- Ring topology: β₁ = 1, one Kawasaki condition
- Complete graph: β₁ = N(N-1)/2 - N + 1, many conditions, high redundancy

## Use Cases
- Fleet device discovery and topology mapping
- Constraint propagation planning
- Holonomy verification scheduling
- Fault-tolerant routing (avoid broken links)

## Status of each feature

These markers reflect what the code actually does today (see `src/`).

- `[implemented]` **Fleet graph, Betti β₁, connected components, BFS path
  finding.** β₁ is computed as `|E| - |V| + c` over the full graph and is
  correct even when a cyclic component coexists with isolated nodes.
- `[implemented]` **Elementary cycle enumeration (`FleetGraph::find_cycles`).**
  Returns each undirected cycle once, deduplicated up to rotation and reversal,
  with no spurious back-and-forth 2-cycles. Verified against triangle (1),
  4-ring (1), tree (0), and K4 (7 = 4 triangles + 3 quadrilaterals, β₁ = 3).
- `[implemented]` **Constraint routing (`ConstraintRouter`).** BFS over
  `constraint_flow` edges; `route` minimizes hop count (not total latency) and
  `total_latency_us` is reported alongside the path.
- `[heuristic]` **Holonomy verification (`HolonomyVerifier`).** The README and
  doc-comments frame this as the Kawasaki condition ("cycle product must be
  identity"). The implementation is an intentional simplification: a cycle is
  flagged consistent iff it contains an even number of `constraint_flow` edges.
  This is a parity proxy, **not** a real group-theoretic holonomy / Kawasaki
  check. Treat the verifier as a smoke test; do not rely on it for correctness
  proofs until a real constraint-map product is implemented.
- `[not started]` Publishing to crates.io. The crate is usable from a Git
  path/git dependency only; the `fleet-topology = "0.1"` line below is an
  aspirational example, not a published package.

## Composable With
- fleet-proto-rs: device and constraint types
- fleet-raid5: security audit uses topology for spatial parity
- fold-compression: fold groups operate on topology edges
- physics-clock: temporal inference uses edge latency

## Install
The crate is not on crates.io yet. Reference it via a Git path, e.g.:
```toml
[dependencies]
fleet-topology = { git = "https://github.com/SuperInstance/fleet-topology-rs" }
```

## License
MIT (see `LICENSE`). The manifest `license` field is `MIT`.
