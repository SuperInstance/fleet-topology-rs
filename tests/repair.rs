use fleet_topology::*;

fn edge(a: &str, b: &str, latency_us: u64, constraint_flow: bool) -> Edge {
    Edge {
        from: a.into(),
        to: b.into(),
        latency_us,
        bandwidth_bps: 1,
        constraint_flow,
    }
}

fn next(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

/// All simple paths from the last vertex of `path` to `goal`.
fn paths(g: &FleetGraph, goal: &str, path: &mut Vec<String>, cost: u64, best: &mut Option<u64>) {
    let v = path.last().unwrap().clone();
    if v == goal {
        *best = Some(best.map_or(cost, |b| b.min(cost)));
        return;
    }
    for e in g.edges().iter().filter(|e| e.constraint_flow) {
        for (a, b) in [(&e.from, &e.to), (&e.to, &e.from)] {
            if *a == v && !path.contains(b) {
                path.push(b.clone());
                paths(g, goal, path, cost + e.latency_us, best);
                path.pop();
            }
        }
    }
}

#[test]
fn matches_brute_force() {
    let mut s = 7;
    for _ in 0..2000 {
        let n = 2 + next(&mut s) % 5;
        let mut g = FleetGraph::new();
        for a in 0..n {
            for b in a + 1..n {
                if next(&mut s).is_multiple_of(2) {
                    let (w, f) = (next(&mut s) % 20, !next(&mut s).is_multiple_of(3));
                    g.add_edge(edge(&a.to_string(), &b.to_string(), w, f));
                }
            }
        }
        let cycles = g.find_cycles().unwrap();
        // Parity of every listed cycle against the basis-only verdict.
        let all_even = cycles.iter().all(|c| {
            (0..c.len())
                .filter(|&i| {
                    let (a, b) = (&c[i], &c[(i + 1) % c.len()]);
                    g.edges().iter().any(|e| {
                        e.constraint_flow
                            && ((&e.from, &e.to) == (a, b) || (&e.to, &e.from) == (a, b))
                    })
                })
                .count()
                % 2
                == 0
        });
        assert_eq!(HolonomyVerifier::new(&g).verify_all().all_even, all_even);
        let mut best = None;
        if g.edges().iter().any(|e| e.from == "0" || e.to == "0") {
            paths(&g, "1", &mut vec!["0".into()], 0, &mut best);
        }
        let got = ConstraintRouter::new(&g).route("0", "1");
        assert_eq!(got.map(|r| r.total_latency_us), best);
    }
}

#[test]
fn large_and_dense_graphs_stay_bounded() {
    let mut ring = FleetGraph::new();
    for i in 0..200_000u32 {
        ring.add_edge(edge(
            &i.to_string(),
            &((i + 1) % 200_000).to_string(),
            1,
            true,
        ));
    }
    assert_eq!(ring.betti1(), 1);
    assert_eq!(ring.find_cycles(), Err(TooManyCycles)); // step limit, no overflow
    assert!(HolonomyVerifier::new(&ring).verify_all().all_even);

    let mut full = FleetGraph::new();
    for a in 0..20 {
        for b in a + 1..20 {
            full.add_edge(edge(&a.to_string(), &b.to_string(), 1, false));
        }
    }
    assert_eq!(full.find_cycles(), Err(TooManyCycles));
}
