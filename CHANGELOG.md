# Changelog

## 0.2.0

- `betti1` and `find_cycles` are correct (0.1.0 reported single edges as cycles,
  listed triangles twice and returned 0 for some graphs with cycles). Both work
  on the simple graph, so repeated edges and self-loops add no cycle.
- `find_cycles` returns a `Result`, with limits, and does not recurse.
- `route` picks the lowest latency, not the fewest hops.
- The holonomy report is now a plain parity report: `all_even`, `odd_cycles`.
  `total_cycles`, `violations` and `all_consistent` are gone.
- Unknown IDs give no path and an empty neighbourhood.
