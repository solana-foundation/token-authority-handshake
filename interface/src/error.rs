//! Stable custom program error codes.

use solana_program_error::ProgramError;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "codama", derive(codama_macros::CodamaErrors))]
pub enum HandshakeError {
    #[cfg_attr(feature = "codama", codama(error("Invalid interface or raw type")))]
    InvalidInterface = 6000,
    #[cfg_attr(
        feature = "codama",
        codama(error("Token-account authorities are not supported"))
    )]
    UnsupportedAuthorityType = 6001,
    #[cfg_attr(feature = "codama", codama(error("Invalid token program")))]
    InvalidTokenProgram = 6002,
    #[cfg_attr(feature = "codama", codama(error("Invalid or uninitialized mint")))]
    InvalidMint = 6003,
    #[cfg_attr(
        feature = "codama",
        codama(error("Receiver is zero or the current holder"))
    )]
    InvalidReceiver = 6004,
    #[cfg_attr(feature = "codama", codama(error("Invalid proposal window")))]
    InvalidWindow = 6005,
    #[cfg_attr(
        feature = "codama",
        codama(error("Renounce cooling period is too short"))
    )]
    CoolingPeriodTooShort = 6006,
    #[cfg_attr(feature = "codama", codama(error("Invalid handshake account")))]
    InvalidHandshakeAccount = 6007,
    #[cfg_attr(
        feature = "codama",
        codama(error("Proposal creation slot does not match"))
    )]
    ProposalMismatch = 6008,
    #[cfg_attr(feature = "codama", codama(error("Proposal is not a transfer")))]
    NotTransfer = 6009,
    #[cfg_attr(feature = "codama", codama(error("Proposal is already acknowledged")))]
    AlreadyAcknowledged = 6010,
    #[cfg_attr(feature = "codama", codama(error("Proposal is not acknowledged")))]
    NotAcknowledged = 6011,
    #[cfg_attr(feature = "codama", codama(error("Proposal has expired")))]
    Expired = 6012,
    #[cfg_attr(feature = "codama", codama(error("Proposal has not expired")))]
    NotExpired = 6013,
    #[cfg_attr(feature = "codama", codama(error("Execution window has not started")))]
    TooEarly = 6014,
    #[cfg_attr(
        feature = "codama",
        codama(error("Current authority does not match proposer"))
    )]
    ProposerMismatch = 6015,
    #[cfg_attr(
        feature = "codama",
        codama(error("Rent payer does not match the record"))
    )]
    RentPayerMismatch = 6016,
    #[cfg_attr(
        feature = "codama",
        codama(error("Receiver does not match the record"))
    )]
    ReceiverMismatch = 6017,
    #[cfg_attr(
        feature = "codama",
        codama(error("Invalid or unsupported receiver multisig"))
    )]
    InvalidMultisig = 6018,
    #[cfg_attr(feature = "codama", codama(error("Proposal already exists")))]
    ProposalExists = 6019,
}

impl From<HandshakeError> for ProgramError {
    fn from(error: HandshakeError) -> Self {
        Self::Custom(error as u32)
    }
}
