use {
    crate::{
        events,
        record::{close, load},
        token::authority_update,
    },
    pinocchio::{AccountView, Address, ProgramResult, error::ProgramError},
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        events::{Cancelled, HandshakeEvent},
    },
};

/// Whoever currently holds the authority withdraws the proposal.
///
/// The canceller is not required to be the proposer: after a raw
/// `SetAuthority`, the new holder must be able to clear a stale record.
pub fn process_cancel(program_id: &Address, accounts: &mut [AccountView]) -> ProgramResult {
    let [
        current_authority,
        mint,
        handshake,
        rent_payer,
        token_program,
        event_authority,
        self_program,
        signers @ ..,
    ] = accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    let state = load(program_id, handshake)?;
    if mint.address() != &state.mint {
        return Err(Error::InvalidHandshakeAccount.into());
    }
    if token_program.address() != &state.token_program {
        return Err(Error::InvalidTokenProgram.into());
    }
    if rent_payer.address() != &state.rent_payer {
        return Err(Error::RentPayerMismatch.into());
    }

    // Holder proof: no-op update, current -> current.
    let current = *current_authority.address();
    authority_update(
        token_program.address(),
        mint,
        current_authority,
        signers,
        state.interface,
        state.raw_type,
        Some(&current),
    )?;
    let context = events::context(handshake.address(), &state);
    close(&state, handshake, rent_payer)?;
    events::emit(
        event_authority,
        self_program,
        HandshakeEvent::Cancelled(Cancelled {
            context,
            cancelled_by: *current_authority.address(),
            rent_payer: state.rent_payer,
        }),
    )
}
