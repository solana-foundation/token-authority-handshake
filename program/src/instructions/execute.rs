use {
    crate::{
        events,
        record::{check_created_slot, close, load},
        token::authority_update,
    },
    pinocchio::{
        AccountView, Address, ProgramResult,
        error::ProgramError,
        sysvars::{Sysvar, clock::Clock},
    },
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        events::{Executed, HandshakeEvent},
        state::MODE_TRANSFER,
    },
};

/// The holder executes the recorded change and the record is closed.
pub fn process_execute(
    program_id: &Address,
    accounts: &mut [AccountView],
    created_slot: u64,
) -> ProgramResult {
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
    check_created_slot(&state, created_slot)?;
    if mint.address() != &state.mint {
        return Err(Error::InvalidHandshakeAccount.into());
    }
    if token_program.address() != &state.token_program {
        return Err(Error::InvalidTokenProgram.into());
    }
    if current_authority.address() != &state.proposer {
        return Err(Error::ProposerMismatch.into());
    }
    if rent_payer.address() != &state.rent_payer {
        return Err(Error::RentPayerMismatch.into());
    }
    let now = Clock::get()?.unix_timestamp;
    if now < i64::from_le_bytes(state.not_before) {
        return Err(Error::TooEarly.into());
    }
    if now > i64::from_le_bytes(state.expires_at) {
        return Err(Error::Expired.into());
    }

    let new_authority = if state.mode == MODE_TRANSFER {
        if state.acknowledged != 1 {
            return Err(Error::NotAcknowledged.into());
        }
        Some(&state.receiver)
    } else {
        None
    };
    authority_update(
        token_program.address(),
        mint,
        current_authority,
        signers,
        state.interface,
        state.raw_type,
        new_authority,
    )?;
    let context = events::context(handshake.address(), &state);
    close(&state, handshake, rent_payer)?;
    events::emit(
        event_authority,
        self_program,
        HandshakeEvent::Executed(Executed {
            context,
            previous_authority: *current_authority.address(),
            receiver: state.receiver,
            mode: state.mode,
            rent_payer: state.rent_payer,
        }),
    )
}
