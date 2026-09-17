//! Test-only caller that proves PDA signer propagation across a real SBF CPI.
#![no_std]
extern crate alloc;

use {
    alloc::vec::Vec,
    pinocchio::{
        AccountView, Address, ProgramResult,
        cpi::{Seed, Signer, invoke_signed_with_slice},
        error::ProgramError,
        instruction::{InstructionAccount, InstructionView},
    },
};

const SIGN_AUTHORITY: u8 = 0b01;
const IGNORE_CPI_FAILURE: u8 = 0b10;

pinocchio::program_entrypoint!(process_instruction);
pinocchio::default_allocator!();
pinocchio::nostd_panic_handler!();

fn process_instruction(
    _program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let [program, authority, forwarded @ ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    let [flags, bump, instruction_data @ ..] = data else {
        return Err(ProgramError::InvalidInstructionData);
    };
    let metas: Vec<_> = forwarded
        .iter()
        .map(|account| {
            InstructionAccount::new(
                account.address(),
                account.is_writable(),
                account.is_signer() || account.address() == authority.address(),
            )
        })
        .collect();
    let bump = [*bump];
    let seeds = [Seed::from(b"authority"), Seed::from(&bump)];
    let signer = Signer::from(&seeds);
    let result = invoke_signed_with_slice(
        &InstructionView {
            program_id: program.address(),
            accounts: &metas,
            data: instruction_data,
        },
        forwarded,
        if *flags & SIGN_AUTHORITY != 0 {
            core::slice::from_ref(&signer)
        } else {
            &[]
        },
    );
    // Bit 1 deliberately tries to ignore a callee failure for the event rollback test.
    // Runtime syscall failures abort this SBF caller before it reaches this branch.
    if *flags & IGNORE_CPI_FAILURE != 0 {
        Ok(())
    } else {
        result
    }
}
