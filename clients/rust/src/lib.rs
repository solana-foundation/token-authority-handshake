//! Rust client for the Token Authority Handshake program.
//!
//! `src/generated` is produced by `@codama/renderers-rust` from `idl.json`
//! via `make generate-clients` and must not be edited by hand.

/// Maximum proposal lifetime, in seconds (30 days).
pub const MAX_WINDOW: i64 = 30 * 24 * 60 * 60;
/// Minimum renounce cooling period, in seconds (24 hours).
pub const MIN_COOLING: i64 = 24 * 60 * 60;

#[allow(clippy::all, unused_imports)]
pub mod generated;

pub use generated::*;
