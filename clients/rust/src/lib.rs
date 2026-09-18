//! Rust client for the Token Authority Handshake program.
//!
//! `src/generated` is produced by `@codama/renderers-rust` from `idl.json`
//! via `make generate-clients` and must not be edited by hand.

#[allow(clippy::all, unused_imports)]
pub mod generated;

pub use {
    generated::*,
    token_authority_handshake_interface::{
        MAX_WINDOW, MIN_COOLING, events,
        pda::{EVENT_AUTHORITY, EVENT_AUTHORITY_BUMP},
    },
};
