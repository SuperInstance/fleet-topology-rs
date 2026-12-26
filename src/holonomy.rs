use crate::graph::FleetGraph;

/// Parity check on the fleet graph's cycles: does every cycle contain an even
/// number of constraint-carrying links?
///
/// This is not a holonomy or Kawasaki check. Edges carry no constraint map, so
/// nothing is composed; only links are counted. An odd cycle is not by itself a
/// fault.
pub struct HolonomyVerifier<'a> {
    graph: &'a FleetGraph,
}

impl<'a> HolonomyVerifier<'a> {
    pub fn new(graph: &'a FleetGraph) -> Self {
        HolonomyVerifier { graph }
    }

    /// Decide parity for all cycles in O((V + E) log V), without listing them:
    /// parity adds up over a cycle basis, so the fundamental cycles of a
    /// spanning forest are enough. `odd_cycles` holds the odd ones among them.
    pub fn verify_all(&self) -> HolonomyReport {
        let (ids, adj) = self.graph.simple();
        let n = ids.len();
        let (mut parent, mut depth) = (vec![0; n], vec![0usize; n]);
        let mut parity = vec![false; n];
        let mut seen = vec![false; n];
        for root in 0..n {
            if seen[root] {
                continue;
            }
            seen[root] = true;
            parent[root] = root;
            let mut queue = std::collections::VecDeque::from([root]);
            while let Some(v) = queue.pop_front() {
                for (&next, &flow) in &adj[v] {
                    if !seen[next] {
                        seen[next] = true;
                        parent[next] = v;
                        depth[next] = depth[v] + 1;
                        parity[next] = parity[v] ^ flow;
                        queue.push_back(next);
                    }
                }
            }
        }
        let mut odd_cycles = Vec::new();
        let mut listed = 0;
        let mut all_even = true;
        for a in 0..n {
            for (&b, &flow) in &adj[a] {
                if b < a || parent[a] == b || parent[b] == a || parity[a] ^ parity[b] == flow {
                    continue;
                }
                all_even = false;
                // Listing is bounded; the verdict above is always complete.
                if listed >= MAX_LISTED_IDS {
                    continue;
                }
                let (mut x, mut y) = (a, b);
                let (mut left, mut right) = (vec![], vec![]);
                while x != y {
                    if depth[x] >= depth[y] {
                        left.push(x);
                        x = parent[x];
                    } else {
                        right.push(y);
                        y = parent[y];
                    }
                }
                left.push(x);
                left.extend(right.into_iter().rev());
                listed += left.len();
                odd_cycles.push(left.iter().map(|&v| ids[v].to_string()).collect());
            }
        }
        HolonomyReport {
            all_even,
            odd_cycles,
            betti1: self.graph.betti1(),
        }
    }
}

/// Once this many node IDs are listed, no further odd cycles are added.
const MAX_LISTED_IDS: usize = 100_000;

#[derive(Debug, Clone)]
pub struct HolonomyReport {
    /// True if every cycle has an even number of constraint-carrying links.
    pub all_even: bool,
    /// Odd fundamental cycles (not every odd cycle; the list is bounded).
    pub odd_cycles: Vec<Vec<String>>,
    pub betti1: usize,
}
