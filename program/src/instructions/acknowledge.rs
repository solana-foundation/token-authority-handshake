use {
    crate::{
        events,
        receiver::validate_receiver,
        record::{check_created_slot, load},
    },
    pinocchio::{
        AccountView, Address, ProgramResult,
        error::ProgramError,
        sysvars::{Sysvar, clock::Clock},
    },
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        events::{Acknowledged, HandshakeEvent},
        state::{Handshake, MODE_TRANSFER},
    },
    wincode::ZeroCopy,
};

/// The receiver proves control of the destination address.
pub fn process_acknowledge(
    program_id: &Address,
    accounts: &mut [AccountView],
    created_slot: u64,
) -> ProgramResult {
    let [
        receiver,
        handshake,
        event_authority,
        self_program,
        signers @ ..,
    ] = accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    let state = load(program_id, handshake)?;
    if state.mode != MODE_TRANSFER {
        return Err(Error::NotTransfer.into());
    }
    check_created_slot(&state, created_slot)?;
    if receiver.address() != &state.receiver {
        return Err(Error::ReceiverMismatch.into());
    }
    if state.acknowledged != 0 {
        return Err(Error::AlreadyAcknowledged.into());
    }
    if Clock::get()?.unix_timestamp > i64::from_le_bytes(state.expires_at) {
        return Err(Error::Expired.into());
    }

    validate_receiver(state.interface, receiver, signers)?;

    {
        let mut data = handshake.try_borrow_mut()?;
        let record =
            Handshake::from_bytes_mut(&mut data).map_err(|_| Error::InvalidHandshakeAccount)?;
        record.acknowledged = 1;
    }
    events::emit(
        event_authority,
        self_program,
        HandshakeEvent::Acknowledged(Acknowledged {
            context: events::context(handshake.address(), &state),
            receiver: state.receiver,
        }),
    )
}
