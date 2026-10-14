//! Rust client for the Token Authority Handshake program.
//!
//! `src/generated` is produced by `@codama/renderers-rust` from `idl.json`
//! via `make generate-clients` and must not be edited by hand.

#[allow(clippy::all, unused_imports)]
pub mod generated;

pub use {
    generated::*,
    token_authority_handshake_interface::{
        MAX_WINDOW, events,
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

    /// Decode a fetched record as `from_account` does, then require the mint,
    /// interface and raw type the caller intends to act on. A genuine record
    /// for another authority passes `from_account` but fails here.
    pub fn from_expected_account(
        owner: &solana_address::Address,
        data: &[u8],
        mint: &solana_address::Address,
        interface: u8,
        raw_type: u8,
    ) -> Result<Self, std::io::Error> {
        let record = Self::from_account(owner, data)?;
        if &record.mint != mint || record.interface != interface || record.raw_type != raw_type {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(record)
    }
}
