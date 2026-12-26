use crate::graph::FleetGraph;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

/// Route messages through the fleet considering constraint propagation.
/// Messages that carry constraints must follow edges with constraint_flow=true.
pub struct ConstraintRouter<'a> {
    graph: &'a FleetGraph,
}

impl<'a> ConstraintRouter<'a> {
    pub fn new(graph: &'a FleetGraph) -> Self {
        ConstraintRouter { graph }
    }

    /// The lowest-latency path over constraint-carrying edges (Dijkstra), with
    /// fewer hops breaking ties. `None` if an ID is unknown, there is no path,
    /// or every path's total latency overflows `u64`.
    pub fn route(&self, from: &str, to: &str) -> Option<Route> {
        let mut adj: HashMap<&str, Vec<(&str, u64)>> = HashMap::new();
        for e in self.graph.edges().iter().filter(|e| e.constraint_flow) {
            adj.entry(&e.from).or_default().push((&e.to, e.latency_us));
            adj.entry(&e.to).or_default().push((&e.from, e.latency_us));
        }
        let from = self.known(from)?;
        let mut best: HashMap<&str, (u64, usize)> = HashMap::from([(from, (0, 0))]);
        let mut parent: HashMap<&str, &str> = HashMap::new();
        let mut heap = BinaryHeap::from([Reverse((0u64, 0usize, from))]);
        while let Some(Reverse((latency, hops, v))) = heap.pop() {
            if v == to {
                let mut path = vec![v.to_string()];
                let mut node = v;
                while let Some(&p) = parent.get(node) {
                    path.push(p.to_string());
                    node = p;
                }
                path.reverse();
                return Some(Route {
                    path,
                    total_latency_us: latency,
                    hops,
                });
            }
            if best[v] < (latency, hops) {
                continue;
            }
            for &(next, step) in adj.get(v).into_iter().flatten() {
                let Some(total) = latency.checked_add(step) else {
                    continue;
                };
                let candidate = (total, hops + 1);
                if best.get(next).is_none_or(|&old| candidate < old) {
                    best.insert(next, candidate);
                    parent.insert(next, v);
                    heap.push(Reverse((total, hops + 1, next)));
                }
            }
        }
        None
    }

    /// The graph's own copy of `id`, if a node or edge names it.
    fn known(&self, id: &str) -> Option<&'a str> {
        let graph: &'a FleetGraph = self.graph;
        let nodes = graph.nodes().iter().map(|n| n.id.as_str());
        let ends = graph.edges().iter().flat_map(|e| [&*e.from, &*e.to]);
        nodes.chain(ends).find(|&x| x == id)
    }

    /// Find all devices that can reach a given device via constraint edges
    /// Includes `device` itself; empty if the ID is unknown.
    pub fn constraint_neighborhood(&self, device: &str) -> Vec<String> {
        if self.known(device).is_none() {
            return Vec::new();
        }
        let constraint_adj: HashMap<&str, Vec<&str>> = self
            .graph
            .edges()
            .iter()
            .filter(|e| e.constraint_flow)
            .fold(HashMap::new(), |mut acc, e| {
                acc.entry(&e.from).or_default().push(&e.to);
                acc.entry(&e.to).or_default().push(&e.from);
                acc
            });

        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut result = Vec::new();

        queue.push_back(device);
        visited.insert(device);

        while let Some(current) = queue.pop_front() {
            result.push(current.to_string());
            if let Some(neighbors) = constraint_adj.get(current) {
                for &next in neighbors {
                    if !visited.contains(next) {
                        visited.insert(next);
                        queue.push_back(next);
                    }
                }
            }
        }
        result
    }
}

#[derive(Debug, Clone)]
pub struct Route {
    pub path: Vec<String>,
    pub total_latency_us: u64,
    pub hops: usize,
}
