//! Fixed account layout. Integer byte arrays contain little-endian values.

use {
    crate::error::HandshakeError,
    solana_address::Address,
    solana_program_error::ProgramError,
    wincode::{SchemaRead, SchemaWrite},
};

pub const INTERFACE_SET_AUTHORITY: u8 = 0;
pub const INTERFACE_METADATA: u8 = 1;
pub const INTERFACE_GROUP: u8 = 2;
pub const MODE_TRANSFER: u8 = 0;
pub const MODE_RENOUNCE: u8 = 1;

/// One proposal per mint, interface and raw authority type.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[wincode(assert_zero_copy)]
#[cfg_attr(
    feature = "codama",
    derive(codama_macros::CodamaAccount),
    codama(discriminator(field = "discriminator")),
    codama(pda = "handshake")
)]
pub struct Handshake {
    #[cfg_attr(feature = "codama", codama(value = 1))]
    pub discriminator: u8,
    pub bump: u8,
    pub interface: u8,
    pub raw_type: u8,
    pub mode: u8,
    pub acknowledged: u8,
    pub padding: [u8; 2],
    pub mint: Address,
    pub token_program: Address,
    pub proposer: Address,
    pub receiver: Address,
    pub rent_payer: Address,
    #[cfg_attr(feature = "codama", codama(type = number(i64)))]
    pub not_before: [u8; 8],
    #[cfg_attr(feature = "codama", codama(type = number(i64)))]
    pub expires_at: [u8; 8],
    #[cfg_attr(feature = "codama", codama(type = number(u64)))]
    pub created_slot: [u8; 8],
}

impl Handshake {
    pub const LEN: usize = 192;
    pub const DISCRIMINATOR: u8 = 1;

    /// Decode exactly one record. Account ownership is checked by the caller.
    pub fn from_bytes(data: &[u8]) -> Result<Self, ProgramError> {
        let record: Self = wincode::deserialize_exact(data)
            .map_err(|_| HandshakeError::InvalidHandshakeAccount)?;
        if record.discriminator != Self::DISCRIMINATOR {
            return Err(HandshakeError::InvalidHandshakeAccount.into());
        }
        Ok(record)
    }
}

const _: () = assert!(core::mem::size_of::<Handshake>() == Handshake::LEN);
const _: () = assert!(core::mem::align_of::<Handshake>() == 1);
