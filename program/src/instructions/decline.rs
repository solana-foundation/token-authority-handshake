use {
    crate::{
        receiver::validate_receiver,
        record::{check_created_slot, close, load},
    },
    pinocchio::{AccountView, Address, ProgramResult, error::ProgramError},
    token_authority_handshake_interface::{error::HandshakeError as Error, state::MODE_TRANSFER},
};

/// The receiver refuses a transfer and returns the record's rent to its payer.
pub fn process_decline(
    program_id: &Address,
    accounts: &mut [AccountView],
    created_slot: u64,
) -> ProgramResult {
    let [receiver, handshake, rent_payer, signers @ ..] = accounts else {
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
    validate_receiver(state.interface, receiver, signers)?;
    close(&state, handshake, rent_payer)
}
