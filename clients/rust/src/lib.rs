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

impl accounts::Handshake {
    /// Decode a fetched record after the same owner, length and discriminator
    /// checks as the program. `from_bytes` alone accepts any account bytes.
    pub fn from_account(
        owner: &solana_address::Address,
        data: &[u8],
    ) -> Result<Self, std::io::Error> {
        if owner != &TOKEN_AUTHORITY_HANDSHAKE_ID
            || data.len() != token_authority_handshake_interface::state::Handshake::LEN
            || data[0] != accounts::HANDSHAKE_DISCRIMINATOR
        {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Self::from_bytes(data)
    }
}
