//!
//! # Example
//!
//! ```
//! //! Basic example for `fleet-topology`, from the README quick-start (verified as a doctest where the crate includes it).
//! #![allow(unused_variables, unused_mut)]
//!
//! use fleet_topology::{Capability, ConstraintRouter, DeviceType, Edge, FleetGraph, Node};
//!
//! fn main() {
//!     let mut g = FleetGraph::new();
//!     for id in ["a", "b"] {
//!         g.add_node(Node {
//!             id: id.into(),
//!             device_type: DeviceType::Jetson,
//!             capability: Capability::Aware,
//!             constraints: vec![],
//!         });
//!     }
//!     g.add_edge(Edge {
//!         from: "a".into(),
//!         to: "b".into(),
//!         latency_us: 5,
//!         bandwidth_bps: 1_000,
//!         constraint_flow: true,
//!     });
//!     assert_eq!(g.betti1(), 0);
//!     let route = ConstraintRouter::new(&g).route("a", "b").unwrap();
//!     assert_eq!(route.total_latency_us, 5);
//!     println!("fleet-topology basic example ok");
//! }
//! ```
//!
pub mod graph;
pub mod holonomy;
pub mod routing;

pub use graph::{
    Capability, DeviceType, Edge, FleetGraph, Node, TooManyCycles, MAX_CYCLES, MAX_STEPS,
};
pub use holonomy::{HolonomyReport, HolonomyVerifier};
pub use routing::{ConstraintRouter, Route};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct Readme;
