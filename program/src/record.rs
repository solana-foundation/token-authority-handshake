//! Loading and closing the handshake record.

use {
    pinocchio::{AccountView, Address, ProgramResult, error::ProgramError},
    token_authority_handshake_interface::{error::HandshakeError as Error, state::Handshake},
};

/// Copies the record out of `handshake` after checking owner, size and discriminator.
///
/// The record is returned by value so that no borrow is held across the CPIs
/// that follow.
pub fn load(program_id: &Address, handshake: &AccountView) -> Result<Handshake, ProgramError> {
    if !handshake.owned_by(program_id) {
        return Err(ProgramError::IllegalOwner);
    }
    if handshake.data_len() != Handshake::LEN {
        return Err(Error::InvalidHandshakeAccount.into());
    }
    let data = handshake.try_borrow()?;
    Handshake::from_bytes(&data)
}

/// Checks that `created_slot` binds the caller to this exact proposal.
pub fn check_created_slot(state: &Handshake, created_slot: u64) -> ProgramResult {
    if u64::from_le_bytes(state.created_slot) != created_slot {
        return Err(Error::ProposalMismatch.into());
    }
    Ok(())
}

/// Moves the record's lamports to `rent_payer` and closes it.
pub fn close(
    state: &Handshake,
    handshake: &mut AccountView,
    rent_payer: &mut AccountView,
) -> ProgramResult {
    if rent_payer.address() != &state.rent_payer {
        return Err(Error::RentPayerMismatch.into());
    }
    let lamports = rent_payer
        .lamports()
        .checked_add(handshake.lamports())
        .ok_or(ProgramError::ArithmeticOverflow)?;
    rent_payer.set_lamports(lamports);
    handshake.set_lamports(0);
    handshake.close()
}
