//! Stable custom program error codes.

use solana_program_error::ProgramError;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaErrors))]
pub enum HandshakeError {
    #[cfg_attr(feature = "codama", codama(error("Invalid interface or raw type")))]
    InvalidInterface = 0,
    #[cfg_attr(
        feature = "codama",
        codama(error("Token-account authorities are not supported"))
    )]
    UnsupportedAuthorityType = 1,
    #[cfg_attr(feature = "codama", codama(error("Invalid token program")))]
    InvalidTokenProgram = 2,
    #[cfg_attr(feature = "codama", codama(error("Invalid or uninitialized mint")))]
    InvalidMint = 3,
    #[cfg_attr(
        feature = "codama",
        codama(error("Receiver is zero or the current holder"))
    )]
    InvalidReceiver = 4,
    #[cfg_attr(feature = "codama", codama(error("Invalid proposal window")))]
    InvalidWindow = 5,
    #[cfg_attr(
        feature = "codama",
        codama(error("Renounce cooling period is too short"))
    )]
    CoolingPeriodTooShort = 6,
    #[cfg_attr(feature = "codama", codama(error("Invalid handshake account")))]
    InvalidHandshakeAccount = 7,
    #[cfg_attr(
        feature = "codama",
        codama(error("Proposal creation slot does not match"))
    )]
    ProposalMismatch = 8,
    #[cfg_attr(feature = "codama", codama(error("Proposal is not a transfer")))]
    NotTransfer = 9,
    #[cfg_attr(feature = "codama", codama(error("Proposal is already acknowledged")))]
    AlreadyAcknowledged = 10,
    #[cfg_attr(feature = "codama", codama(error("Proposal is not acknowledged")))]
    NotAcknowledged = 11,
    #[cfg_attr(feature = "codama", codama(error("Proposal has expired")))]
    Expired = 12,
    #[cfg_attr(feature = "codama", codama(error("Proposal has not expired")))]
    NotExpired = 13,
    #[cfg_attr(feature = "codama", codama(error("Execution window has not started")))]
    TooEarly = 14,
    #[cfg_attr(
        feature = "codama",
        codama(error("Current authority does not match proposer"))
    )]
    ProposerMismatch = 15,
    #[cfg_attr(
        feature = "codama",
        codama(error("Rent payer does not match the record"))
    )]
    RentPayerMismatch = 16,
    #[cfg_attr(
        feature = "codama",
        codama(error("Receiver does not match the record"))
    )]
    ReceiverMismatch = 17,
    #[cfg_attr(
        feature = "codama",
        codama(error("Invalid or unsupported receiver multisig"))
    )]
    InvalidMultisig = 18,
}

impl From<HandshakeError> for ProgramError {
    fn from(error: HandshakeError) -> Self {
        Self::Custom(error as u32)
    }
}
