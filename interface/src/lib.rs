//! Interface for the Token Authority Handshake program.
//!
//! Everything another party needs to talk to the program without pulling in
//! its implementation: instruction and state layouts, errors, PDA seeds and
//! the encoding of the authority-update CPIs the program issues.
//!
//! Wire types land here in the next step; this crate currently only carries
//! the program ID so the IDL and client pipelines can be exercised.

#![no_std]

solana_address::declare_id!("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X");

#[cfg(feature = "codama")]
codama_macros::codama_program!(name = "token_authority_handshake");
