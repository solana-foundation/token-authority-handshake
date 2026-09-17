//! Shared receiver proof for Acknowledge and Decline.

use {
    crate::token::{MAX_MULTISIG_SIGNERS, MULTISIG_LEN, is_supported_token_program},
    pinocchio::{AccountView, ProgramResult, error::ProgramError},
    token_authority_handshake_interface::{
        error::HandshakeError as Error, state::INTERFACE_SET_AUTHORITY,
    },
};

pub fn validate_receiver(
    interface: u8,
    receiver: &AccountView,
    signers: &[AccountView],
) -> ProgramResult {
    let is_multisig =
        is_supported_token_program(receiver.owner()) && receiver.data_len() == MULTISIG_LEN;
    if is_multisig {
        // Metadata and group authorities require a direct signer; a native
        // multisig could never exercise them, so it may not receive them.
        if interface != INTERFACE_SET_AUTHORITY {
            return Err(Error::InvalidMultisig.into());
        }
        validate_multisig(receiver, signers)?;
    } else if !receiver.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    Ok(())
}

/// Mirrors the token program's `validate_owner` for a native multisig:
/// at least `m` member positions must have signed, and a member that is
/// present without signing is an error.
fn validate_multisig(multisig: &AccountView, signers: &[AccountView]) -> ProgramResult {
    let data = multisig.try_borrow()?;
    let (m, n, is_initialized) = (data[0], data[1], data[2]);
    if is_initialized != 1 || m == 0 || m > n || usize::from(n) > MAX_MULTISIG_SIGNERS {
        return Err(Error::InvalidMultisig.into());
    }
    let members = data[3..].chunks_exact(32).take(usize::from(n));
    let mut matched = [false; MAX_MULTISIG_SIGNERS];
    let mut num_signers: u8 = 0;
    for signer in signers {
        for (member, matched) in members.clone().zip(matched.iter_mut()) {
            if !*matched && member == signer.address().as_ref() {
                if !signer.is_signer() {
                    return Err(ProgramError::MissingRequiredSignature);
                }
                *matched = true;
                num_signers = num_signers.saturating_add(1);
            }
        }
    }
    if num_signers < m {
        return Err(ProgramError::MissingRequiredSignature);
    }
    Ok(())
}
