//! Small, dependency-free pure policy core for the WEAVE bootstrap.
//!
//! This crate does not parse source, prove purity, run tests, store assets, or
//! perform I/O. Evidence is supplied by trusted boundary services. The policy
//! decision remains a deterministic function of inputs, policy, and explicit time.

pub mod adapters;
pub mod apply;
pub mod archive;
pub mod evolution;
pub mod jobs;
pub mod ledger;
pub mod policy;
pub mod reconcile;
pub mod retrieval;
pub mod stable;
pub mod standards;
pub mod templates;
pub mod vault;
pub mod workshop;

/// Product version is intentionally distinct from the bootstrap pack version.
pub const PRODUCT_VERSION: &str = env!("CARGO_PKG_VERSION");
