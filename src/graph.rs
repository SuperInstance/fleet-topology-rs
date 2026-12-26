use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// Fleet topology graph.
/// Nodes are devices, edges are communication links.
/// Constraints propagate along edges.
/// See [`crate::HolonomyVerifier`] for the parity check on cycles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetGraph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub device_type: DeviceType,
    pub capability: Capability,
    pub constraints: Vec<String>, // constraint IDs
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub latency_us: u64,
    pub bandwidth_bps: u64,
    pub constraint_flow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeviceType {
    RobotArm,
    SensorArray,
    Esp32,
    Jetson,
    Fpga,
    Gateway,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Capability {
    Raw,
    Aware,
    Enforcing,
    Commander,
}

impl FleetGraph {
    pub fn new() -> Self {
        FleetGraph {
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: Node) {
        self.nodes.push(node);
    }

    pub fn add_edge(&mut self, edge: Edge) {
        self.edges.push(edge);
    }

    /// The graph every computation below uses: one vertex per distinct ID
    /// (declared nodes and edge endpoints), one link per unordered pair of
    /// different IDs. The flag is true if any edge of that pair carries
    /// constraints. Self-loops and repeated edges add no cycle.
    pub(crate) fn simple(&self) -> (Vec<&str>, Vec<BTreeMap<usize, bool>>) {
        let ids: BTreeSet<&str> = self
            .nodes
            .iter()
            .map(|n| n.id.as_str())
            .chain(self.edges.iter().flat_map(|e| [&*e.from, &*e.to]))
            .collect();
        let ids: Vec<&str> = ids.into_iter().collect();
        let index: HashMap<&str, usize> = ids.iter().copied().zip(0..).collect();
        let mut adj = vec![BTreeMap::new(); ids.len()];
        for e in &self.edges {
            let (a, b) = (index[e.from.as_str()], index[e.to.as_str()]);
            if a != b {
                *adj[a].entry(b).or_insert(false) |= e.constraint_flow;
                *adj[b].entry(a).or_insert(false) |= e.constraint_flow;
            }
        }
        (ids, adj)
    }

    /// Find all elementary cycles (length 3 or more) of the undirected graph.
    ///
    /// Each cycle is listed once, starting at its smallest ID, without repeating
    /// the closing node. The number of cycles can grow exponentially, so the
    /// search stops with [`TooManyCycles`] past [`MAX_CYCLES`] results or
    /// [`MAX_STEPS`] search steps.
    pub fn find_cycles(&self) -> Result<Vec<Vec<String>>, TooManyCycles> {
        let (ids, adj) = self.simple();
        let adj: Vec<Vec<usize>> = adj.iter().map(|m| m.keys().copied().collect()).collect();
        let mut cycles = Vec::new();
        let mut on_path = vec![false; ids.len()];
        let mut steps = 0usize;
        for start in 0..ids.len() {
            // (vertex, next neighbour to try); an explicit stack, not recursion.
            let mut path = vec![(start, 0)];
            on_path[start] = true;
            while let Some(&(v, i)) = path.last() {
                let Some(&next) = adj[v].get(i) else {
                    on_path[v] = false;
                    path.pop();
                    continue;
                };
                path.last_mut().expect("not empty").1 += 1;
                steps += 1;
                if steps > MAX_STEPS {
                    return Err(TooManyCycles);
                }
                if next == start {
                    // The second test keeps one of the two directions.
                    if path.len() >= 3 && path[1].0 < v {
                        if cycles.len() == MAX_CYCLES {
                            return Err(TooManyCycles);
                        }
                        cycles.push(path.iter().map(|&(u, _)| ids[u].to_string()).collect());
                    }
                } else if next > start && !on_path[next] {
                    on_path[next] = true;
                    path.push((next, 0));
                }
            }
        }
        Ok(cycles)
    }

    /// First Betti number β₁ = |E| - |V| + c of the simple graph (see
    /// `find_cycles`): the number of independent cycles.
    pub fn betti1(&self) -> usize {
        let (ids, adj) = self.simple();
        let links = adj.iter().map(BTreeMap::len).sum::<usize>() / 2;
        links + components(&adj) - ids.len()
    }

    /// A path with the fewest hops (BFS). `None` if there is none or an ID is
    /// unknown.
    pub fn find_path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let (ids, adj) = self.simple();
        let start = ids.binary_search(&from).ok()?;
        let goal = ids.binary_search(&to).ok()?;
        let mut parent = vec![None; ids.len()];
        parent[start] = Some(start);
        let mut queue = VecDeque::from([start]);
        while let Some(v) = queue.pop_front() {
            for &next in adj[v].keys() {
                if parent[next].is_none() {
                    parent[next] = Some(v);
                    queue.push_back(next);
                }
            }
        }
        parent[goal]?;
        let mut path = vec![goal];
        while *path.last().expect("not empty") != start {
            path.push(parent[*path.last().expect("not empty")]?);
        }
        Some(path.iter().rev().map(|&v| ids[v].to_string()).collect())
    }

    /// Get neighbors of a node
    pub fn neighbors(&self, node_id: &str) -> Vec<&Node> {
        let neighbor_ids: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| e.from == node_id || e.to == node_id)
            .map(|e| {
                if e.from == node_id {
                    e.to.as_str()
                } else {
                    e.from.as_str()
                }
            })
            .collect();

        self.nodes
            .iter()
            .filter(|n| neighbor_ids.contains(n.id.as_str()))
            .collect()
    }

    /// Constraint propagation: find all devices that should know about a constraint
    pub fn constraint_reach(&self, constraint_id: &str) -> Vec<&Node> {
        // Start from nodes that have this constraint, propagate along constraint_flow edges
        let sources: HashSet<&str> = self
            .nodes
            .iter()
            .filter(|n| n.constraints.contains(&constraint_id.to_string()))
            .map(|n| n.id.as_str())
            .collect();

        if sources.is_empty() {
            return Vec::new();
        }

        let constraint_adj: HashMap<&str, Vec<&str>> = self
            .edges
            .iter()
            .filter(|e| e.constraint_flow)
            .fold(HashMap::new(), |mut acc, e| {
                acc.entry(&e.from).or_default().push(&e.to);
                acc.entry(&e.to).or_default().push(&e.from);
                acc
            });

        let mut reachable = HashSet::new();
        let mut queue: VecDeque<&str> = sources.iter().copied().collect();
        for &s in &sources {
            reachable.insert(s);
        }

        while let Some(current) = queue.pop_front() {
            if let Some(neighbors) = constraint_adj.get(current) {
                for &next in neighbors {
                    if !reachable.contains(next) {
                        reachable.insert(next);
                        queue.push_back(next);
                    }
                }
            }
        }

        self.nodes
            .iter()
            .filter(|n| reachable.contains(n.id.as_str()))
            .collect()
    }

    /// Check if graph is connected
    pub fn is_connected(&self) -> bool {
        components(&self.simple().1) <= 1
    }

    /// Get reference to nodes
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Get reference to edges
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }
}

impl Default for FleetGraph {
    fn default() -> Self {
        Self::new()
    }
}

fn components(adj: &[BTreeMap<usize, bool>]) -> usize {
    let mut seen = vec![false; adj.len()];
    let mut count = 0;
    for root in 0..adj.len() {
        if seen[root] {
            continue;
        }
        count += 1;
        seen[root] = true;
        let mut todo = vec![root];
        while let Some(v) = todo.pop() {
            for &next in adj[v].keys() {
                if !seen[next] {
                    seen[next] = true;
                    todo.push(next);
                }
            }
        }
    }
    count
}

/// Most cycles [`FleetGraph::find_cycles`] will return.
pub const MAX_CYCLES: usize = 10_000;
/// Most search steps [`FleetGraph::find_cycles`] will take.
pub const MAX_STEPS: usize = 5_000_000;

/// The graph has too many cycles to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyCycles;

impl std::fmt::Display for TooManyCycles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("too many cycles to list")
    }
}

impl std::error::Error for TooManyCycles {}
