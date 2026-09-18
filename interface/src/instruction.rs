//! Instruction tags, arguments and ordered account metadata.
//!
//! Holder and receiver accounts may be direct signers or native multisigs.
//! Multisig member signatures follow the named accounts as remaining accounts.

use {
    solana_address::Address,
    solana_program_error::ProgramError,
    wincode::{SchemaRead, SchemaWrite},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, SchemaRead, SchemaWrite)]
#[wincode(tag_encoding = "u8")]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaInstructions))]
pub enum HandshakeInstruction {
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "current_authority", signer = "either")),
        codama(account(name = "payer", signer, writable)),
        codama(account(name = "mint", writable)),
        codama(account(name = "handshake", writable)),
        codama(account(name = "token_program")),
        codama(account(name = "system_program", default_value = program("system"))),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X"))),
        codama(remaining_accounts(argument("multisig_signers"), signer, optional))
    )]
    Propose {
        interface: u8,
        raw_type: u8,
        receiver: Option<Address>,
        not_before: i64,
        expires_at: i64,
    },
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "receiver", signer = "either")),
        codama(account(name = "handshake", writable)),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X"))),
        codama(remaining_accounts(argument("multisig_signers"), signer, optional))
    )]
    Acknowledge { created_slot: u64 },
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "current_authority", signer = "either")),
        codama(account(name = "mint", writable)),
        codama(account(name = "handshake", writable)),
        codama(account(name = "rent_payer", writable)),
        codama(account(name = "token_program")),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X"))),
        codama(remaining_accounts(argument("multisig_signers"), signer, optional))
    )]
    Execute { created_slot: u64 },
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "current_authority", signer = "either")),
        codama(account(name = "mint", writable)),
        codama(account(name = "handshake", writable)),
        codama(account(name = "rent_payer", writable)),
        codama(account(name = "token_program")),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X"))),
        codama(remaining_accounts(argument("multisig_signers"), signer, optional))
    )]
    Cancel,
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "handshake", writable)),
        codama(account(name = "rent_payer", writable)),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X")))
    )]
    Expire,
    #[cfg_attr(
        feature = "codama",
        codama(account(name = "receiver", signer = "either")),
        codama(account(name = "handshake", writable)),
        codama(account(name = "rent_payer", writable)),
        codama(account(name = "event_authority", default_value = public_key("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N"))),
        codama(account(name = "self_program", default_value = public_key("Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X"))),
        codama(remaining_accounts(argument("multisig_signers"), signer, optional))
    )]
    Decline { created_slot: u64 },
}

impl HandshakeInstruction {
    /// Decode the wire format, rejecting unknown tags and trailing bytes.
    pub fn unpack(data: &[u8]) -> Result<Self, ProgramError> {
        wincode::deserialize_exact(data).map_err(|_| ProgramError::InvalidInstructionData)
    }
}
