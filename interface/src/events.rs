//! Lifecycle event payloads and the Anchor-compatible self-CPI envelope.

use {
    solana_address::Address,
    solana_program_error::ProgramError,
    wincode::{SchemaRead, SchemaWrite, TypeMeta, config::DefaultConfig},
};

/// Self-CPI event marker, matching Anchor's `emit_cpi!` wire format without an Anchor dependency.
/// Followed by the event-type discriminator and payload.
/// Source: <https://docs.rs/anchor-lang/0.32.1/src/anchor_lang/event.rs.html>
pub const EVENT_CPI_PREFIX: [u8; 8] = 0x1d9acb512ea545e4_u64.to_le_bytes();
pub const EVENT_DISCRIMINATOR_LEN: usize = 8;
/// Prefix and event-type discriminator, before the payload.
pub const EVENT_HEADER_LEN: usize = EVENT_CPI_PREFIX.len() + EVENT_DISCRIMINATOR_LEN;
/// Stack buffer capacity for an encoded event.
pub const EVENT_BUFFER_LEN: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaType))]
pub struct EventContext {
    pub handshake: Address,
    pub created_slot: u64,
    pub mint: Address,
    pub interface: u8,
    pub raw_type: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Proposed {
    pub context: EventContext,
    pub token_program: Address,
    pub proposer: Address,
    pub receiver: Address,
    pub rent_payer: Address,
    pub mode: u8,
    pub not_before: i64,
    pub expires_at: i64,
}

impl Proposed {
    /// First 8 bytes of SHA-256("event:Proposed"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Proposed");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Acknowledged {
    pub context: EventContext,
    pub receiver: Address,
}

impl Acknowledged {
    /// First 8 bytes of SHA-256("event:Acknowledged"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Acknowledged");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Executed {
    pub context: EventContext,
    pub previous_authority: Address,
    pub receiver: Address,
    pub mode: u8,
    pub rent_payer: Address,
}

impl Executed {
    /// First 8 bytes of SHA-256("event:Executed"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Executed");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Cancelled {
    pub context: EventContext,
    pub cancelled_by: Address,
    pub rent_payer: Address,
}

impl Cancelled {
    /// First 8 bytes of SHA-256("event:Cancelled"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Cancelled");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Expired {
    pub context: EventContext,
    pub rent_payer: Address,
}

impl Expired {
    /// First 8 bytes of SHA-256("event:Expired"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Expired");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaEvent))]
pub struct Declined {
    pub context: EventContext,
    pub receiver: Address,
    pub rent_payer: Address,
}

impl Declined {
    /// First 8 bytes of SHA-256("event:Declined"), identifying this event type.
    pub const DISCRIMINATOR: [u8; EVENT_DISCRIMINATOR_LEN] = event_discriminator("Declined");
    /// Encoded length including the prefix and event discriminator.
    pub const LEN: usize = EVENT_HEADER_LEN + payload_len::<Self>();
}

/// Decoded event; this enum itself is never serialized with a variant tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeEvent {
    Proposed(Proposed),
    Acknowledged(Acknowledged),
    Executed(Executed),
    Cancelled(Cancelled),
    Expired(Expired),
    Declined(Declined),
}

impl HandshakeEvent {
    /// Write a complete self-CPI envelope into the caller's buffer.
    pub fn pack(&self, buffer: &mut [u8]) -> Result<usize, ProgramError> {
        match self {
            Self::Proposed(value) => encode_payload(buffer, &Proposed::DISCRIMINATOR, value),
            Self::Acknowledged(value) => {
                encode_payload(buffer, &Acknowledged::DISCRIMINATOR, value)
            }
            Self::Executed(value) => encode_payload(buffer, &Executed::DISCRIMINATOR, value),
            Self::Cancelled(value) => encode_payload(buffer, &Cancelled::DISCRIMINATOR, value),
            Self::Expired(value) => encode_payload(buffer, &Expired::DISCRIMINATOR, value),
            Self::Declined(value) => encode_payload(buffer, &Declined::DISCRIMINATOR, value),
        }
    }

    /// Decode bytes from this program. Transaction success must be checked separately.
    pub fn unpack(program_id: &Address, data: &[u8]) -> Result<Self, ProgramError> {
        if program_id != &crate::ID {
            return Err(ProgramError::IncorrectProgramId);
        }
        validate_envelope(data)?;
        let discriminator: [u8; EVENT_DISCRIMINATOR_LEN] = data
            [EVENT_CPI_PREFIX.len()..EVENT_HEADER_LEN]
            .try_into()
            .unwrap();
        let payload = &data[EVENT_HEADER_LEN..];
        match discriminator {
            Proposed::DISCRIMINATOR => wincode::deserialize_exact(payload).map(Self::Proposed),
            Acknowledged::DISCRIMINATOR => {
                wincode::deserialize_exact(payload).map(Self::Acknowledged)
            }
            Executed::DISCRIMINATOR => wincode::deserialize_exact(payload).map(Self::Executed),
            Cancelled::DISCRIMINATOR => wincode::deserialize_exact(payload).map(Self::Cancelled),
            Expired::DISCRIMINATOR => wincode::deserialize_exact(payload).map(Self::Expired),
            Declined::DISCRIMINATOR => wincode::deserialize_exact(payload).map(Self::Declined),
            _ => return Err(ProgramError::InvalidInstructionData),
        }
        .map_err(|_| ProgramError::InvalidInstructionData)
    }
}

fn encode_payload<T: SchemaWrite<DefaultConfig, Src = T>>(
    buffer: &mut [u8],
    discriminator: &[u8; EVENT_DISCRIMINATOR_LEN],
    payload: &T,
) -> Result<usize, ProgramError> {
    let length = const { EVENT_HEADER_LEN + payload_len::<T>() };
    let data = buffer
        .get_mut(..length)
        .ok_or(ProgramError::InvalidInstructionData)?;
    data[..EVENT_CPI_PREFIX.len()].copy_from_slice(&EVENT_CPI_PREFIX);
    data[EVENT_CPI_PREFIX.len()..EVENT_HEADER_LEN].copy_from_slice(discriminator);
    wincode::serialize_into(&mut data[EVENT_HEADER_LEN..], payload)
        .map_err(|_| ProgramError::InvalidInstructionData)?;
    Ok(length)
}

/// Anchor-compatible event discriminator, evaluated by the associated constants.
const fn event_discriminator(name: &str) -> [u8; EVENT_DISCRIMINATOR_LEN] {
    let hash = sha2_const_stable::Sha256::new()
        .update(b"event:")
        .update(name.as_bytes())
        .finalize();
    *hash.first_chunk::<EVENT_DISCRIMINATOR_LEN>().unwrap()
}

/// Serialized payload size from wincode, excluding Rust struct padding.
const fn payload_len<T: SchemaWrite<DefaultConfig>>() -> usize {
    match T::TYPE_META {
        TypeMeta::Static { size, .. } => size,
        TypeMeta::Dynamic => panic!("Event payloads must have a fixed encoded size"),
    }
}

/// Check the self-CPI prefix and header length; sender authentication is separate.
#[inline]
pub fn validate_envelope(data: &[u8]) -> Result<(), ProgramError> {
    if data.len() < EVENT_HEADER_LEN || !data.starts_with(&EVENT_CPI_PREFIX) {
        return Err(ProgramError::InvalidInstructionData);
    }
    Ok(())
}
