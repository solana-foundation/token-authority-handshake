use {
    crate::record::{close, load},
    pinocchio::{
        AccountView, Address, ProgramResult,
        error::ProgramError,
        sysvars::{Sysvar, clock::Clock},
    },
    token_authority_handshake_interface::error::HandshakeError as Error,
};

/// Anyone closes an expired record; lamports return to the recorded rent payer.
pub fn process_expire(program_id: &Address, accounts: &mut [AccountView]) -> ProgramResult {
    let [handshake, rent_payer, ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    let state = load(program_id, handshake)?;
    if Clock::get()?.unix_timestamp <= i64::from_le_bytes(state.expires_at) {
        return Err(Error::NotExpired.into());
    }
    close(&state, handshake, rent_payer)
}
