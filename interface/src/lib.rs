//! Wire interface for the Token Authority Handshake program.

#![no_std]

pub mod error;
pub mod events;
pub mod instruction;
pub mod pda;
pub mod state;

/// Maximum proposal lifetime, in seconds (30 days).
pub const MAX_WINDOW: i64 = 30 * 24 * 60 * 60;
/// Minimum renounce cooling period, in seconds (24 hours).
pub const MIN_COOLING: i64 = 24 * 60 * 60;

solana_address::declare_id!("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X");

#[cfg(feature = "codama")]
codama_macros::codama_program!(name = "token_authority_handshake");
