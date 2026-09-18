use {
    crate::{
        events,
        record::{close, load},
    },
    pinocchio::{
        AccountView, Address, ProgramResult,
        error::ProgramError,
        sysvars::{Sysvar, clock::Clock},
    },
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        events::{Expired, HandshakeEvent},
    },
};

/// Anyone closes an expired record; lamports return to the recorded rent payer.
pub fn process_expire(program_id: &Address, accounts: &mut [AccountView]) -> ProgramResult {
    let [handshake, rent_payer, event_authority, self_program, ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    let state = load(program_id, handshake)?;
    if Clock::get()?.unix_timestamp <= i64::from_le_bytes(state.expires_at) {
        return Err(Error::NotExpired.into());
    }
    let context = events::context(handshake.address(), &state);
    close(&state, handshake, rent_payer)?;
    events::emit(
        event_authority,
        self_program,
        HandshakeEvent::Expired(Expired {
            context,
            rent_payer: state.rent_payer,
        }),
    )
}
