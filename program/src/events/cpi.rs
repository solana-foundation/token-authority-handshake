//! Authenticated event self-CPI, independent of application payloads and codecs.

use {
    pinocchio::{
        AccountView, Address, ProgramResult,
        cpi::{Seed, Signer, invoke_signed},
        error::ProgramError,
        instruction::{InstructionAccount, InstructionView},
    },
    token_authority_handshake_interface::{events::validate_envelope, pda::EVENT_AUTHORITY_SEED},
};

pub struct EventCpi {
    pub program_id: Address,
    pub authority: Address,
    pub bump: u8,
}

impl EventCpi {
    pub fn emit(
        &self,
        authority: &AccountView,
        self_program: &AccountView,
        data: &[u8],
    ) -> ProgramResult {
        if self_program.address() != &self.program_id {
            return Err(ProgramError::IncorrectProgramId);
        }
        if authority.address() != &self.authority {
            return Err(ProgramError::InvalidSeeds);
        }
        validate_envelope(data)?;
        let bump = [self.bump];
        let seeds = [Seed::from(EVENT_AUTHORITY_SEED), Seed::from(&bump)];
        let signer = Signer::from(&seeds);
        invoke_signed(
            &InstructionView {
                program_id: &self.program_id,
                accounts: &[InstructionAccount::new(&self.authority, false, true)],
                data,
            },
            &[authority],
            &[signer],
        )
    }

    pub fn process(&self, accounts: &[AccountView], data: &[u8]) -> ProgramResult {
        let [authority] = accounts else {
            return Err(if accounts.is_empty() {
                ProgramError::NotEnoughAccountKeys
            } else {
                ProgramError::InvalidArgument
            });
        };
        if authority.address() != &self.authority {
            return Err(ProgramError::InvalidSeeds);
        }
        if !authority.is_signer() {
            return Err(ProgramError::MissingRequiredSignature);
        }
        validate_envelope(data)
    }
}
