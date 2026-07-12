use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// Fleet topology graph.
/// Nodes are devices, edges are communication links.
/// Constraints propagate along edges.
/// Holonomy (cycle consistency) verified on every cycle.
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

    /// Find all elementary cycles of the (undirected) fleet graph.
    ///
    /// Each cycle is returned as the ordered list of its node IDs, without
    /// repeating the closing node (the cycle `[a, b, c]` represents a-b-c-a).
    /// Cycles are deduplicated up to rotation and reversal, so the same loop
    /// traversed in either direction or starting from any node is reported once.
    ///
    /// Correctness notes (the previous implementation got both of these wrong):
    ///   * A simple cycle in an undirected graph has length >= 3. The old code
    ///     also recorded length-2 "cycles" caused by traversing a single edge
    ///     out and back (e.g. triangle `a,b,c` yielded `[a,b]`, `[a,c]`, `[b,c]`).
    ///   * The old dedup normalized by rotation only, so each cycle was reported
    ///     twice (once per traversal direction): a 4-ring produced 6 entries.
    pub fn find_cycles(&self) -> Vec<Vec<String>> {
        let adj = self.build_adjacency();
        let node_ids: Vec<&str> = self.nodes.iter().map(|n| n.id.as_str()).collect();

        let mut cycles: Vec<Vec<String>> = Vec::new();

        // Enumerate each elementary cycle exactly once from its minimum node.
        // From `start` we only recurse into neighbors strictly greater than
        // `start` (so `start` stays the cycle minimum) and close only back to
        // `start`. The `stack.len() >= 3` check drops spurious 2-cycles.
        let mut stack: Vec<&str> = Vec::new();
        let mut in_stack: HashSet<&str> = HashSet::new();

        for &start in &node_ids {
            stack.clear();
            in_stack.clear();
            stack.push(start);
            in_stack.insert(start);
            dfs_cycles(&adj, start, start, &mut stack, &mut in_stack, &mut cycles);
        }

        // Deduplicate by canonical form: rotate so the minimum element is first,
        // then take the lexicographically smaller of the two directions.
        let mut seen: HashSet<Vec<String>> = HashSet::new();
        let mut unique: Vec<Vec<String>> = Vec::new();
        for cycle in cycles {
            if cycle.len() < 3 {
                continue;
            }
            let key = canonical_cycle(&cycle);
            if seen.insert(key) {
                unique.push(cycle);
            }
        }
        unique
    }

    fn build_adjacency(&self) -> HashMap<&str, Vec<&str>> {
        let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &self.edges {
            adj.entry(&edge.from).or_default().push(&edge.to);
            adj.entry(&edge.to).or_default().push(&edge.from);
        }
        adj
    }

    /// Compute the first Betti number (cyclomatic number) β₁ = |E| - |V| + c,
    /// where c is the number of connected components. β₁ counts the independent
    /// cycles of the graph and is always `>= 0` for any well-formed graph
    /// (every connected component with V' nodes has at least V'-1 edges via its
    /// spanning tree, so |E| + c >= |V|).
    ///
    /// The guard `if edges.len() >= nodes.len()` previously short-circuited to 0
    /// whenever |E| < |V|. That is wrong when a small cyclic component coexists
    /// with isolated nodes: e.g. a 3-node ring plus two isolated nodes has
    /// |E|=3, |V|=5, c=3 => β₁=1, but the guard returned 0.
    pub fn betti1(&self) -> usize {
        let c = self.connected_components();
        let e = self.edges.len() as isize;
        let v = self.nodes.len() as isize;
        let beta = e - v + c as isize;
        if beta < 0 {
            0
        } else {
            beta as usize
        }
    }

    /// Find path between two nodes (BFS)
    pub fn find_path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let adj = self.build_adjacency();
        let mut queue = VecDeque::new();
        let mut parent: HashMap<String, Option<String>> = HashMap::new();

        queue.push_back(from.to_string());
        parent.insert(from.to_string(), None);

        while let Some(current) = queue.pop_front() {
            if current == to {
                // Reconstruct path
                let mut path = Vec::new();
                let mut node = Some(to.to_string());
                while let Some(n) = node {
                    path.push(n.clone());
                    node = parent.get(&n).and_then(|p| p.clone());
                }
                path.reverse();
                return Some(path);
            }

            if let Some(neighbors) = adj.get(current.as_str()) {
                for neighbor in neighbors {
                    let n = neighbor.to_string();
                    if !parent.contains_key(&n) {
                        parent.insert(n.clone(), Some(current.clone()));
                        queue.push_back(n);
                    }
                }
            }
        }
        None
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
                    let _next_s = next.to_string();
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
        if self.nodes.is_empty() {
            return true;
        }
        self.connected_components() <= 1
    }

    fn connected_components(&self) -> usize {
        if self.nodes.is_empty() {
            return 0;
        }

        let adj = self.build_adjacency();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut components = 0;

        for node in &self.nodes {
            if visited.contains(node.id.as_str()) {
                continue;
            }
            components += 1;
            let mut queue = VecDeque::new();
            queue.push_back(node.id.as_str());
            visited.insert(node.id.as_str());

            while let Some(current) = queue.pop_front() {
                if let Some(neighbors) = adj.get(current) {
                    for &next in neighbors {
                        if !visited.contains(next) {
                            visited.insert(next);
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        components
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

/// Depth-first enumeration of elementary cycles closing back to `start`.
///
/// `stack` always begins with `start` and `in_stack` mirrors it. From the
/// current node we consider each neighbor: if it is `start` and the path is at
/// least 3 long we record a cycle; otherwise, if it is strictly greater than
/// `start` (keeping `start` the cycle minimum) and not already on the stack, we
/// recurse. We never revisit an in-stack node, so every recorded cycle is
/// elementary (no repeated vertices).
fn dfs_cycles<'a>(
    adj: &HashMap<&'a str, Vec<&'a str>>,
    start: &'a str,
    current: &'a str,
    stack: &mut Vec<&'a str>,
    in_stack: &mut HashSet<&'a str>,
    cycles: &mut Vec<Vec<String>>,
) {
    if let Some(neighbors) = adj.get(current) {
        for &next in neighbors {
            if next == start {
                if stack.len() >= 3 {
                    cycles.push(stack.iter().map(|s| s.to_string()).collect());
                }
            } else if next > start && !in_stack.contains(next) {
                stack.push(next);
                in_stack.insert(next);
                dfs_cycles(adj, start, next, stack, in_stack, cycles);
                stack.pop();
                in_stack.remove(next);
            }
        }
    }
}

/// Canonical key for an undirected cycle, identical up to rotation and reversal.
fn canonical_cycle(cycle: &[String]) -> Vec<String> {
    let forward = rotate_min_to_front(cycle);
    let reversed: Vec<String> = cycle.iter().rev().cloned().collect();
    let backward = rotate_min_to_front(&reversed);
    forward.min(backward)
}

fn rotate_min_to_front(cycle: &[String]) -> Vec<String> {
    let min_idx = cycle
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| *v)
        .map(|(i, _)| i)
        .expect("canonical_cycle called on non-empty cycle");
    cycle
        .iter()
        .skip(min_idx)
        .chain(cycle.iter().take(min_idx))
        .cloned()
        .collect()
}
