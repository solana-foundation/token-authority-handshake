//! Smoke test: the ELF loads into Mollusk next to both token programs and
//! the stub entrypoint rejects any instruction.

use {
    mollusk_svm::{Mollusk, result::Check},
    mollusk_svm_programs_token::{token, token2022},
    solana_instruction::Instruction,
    solana_program_error::ProgramError,
};

fn init_mollusk() -> Mollusk {
    let mut mollusk = Mollusk::new(
        &token_authority_handshake_interface::id(),
        "token_authority_handshake_program",
    );
    token::add_program(&mut mollusk);
    token2022::add_program(&mut mollusk);
    mollusk
}

#[test]
fn stub_rejects_every_instruction() {
    let mollusk = init_mollusk();
    let instruction =
        Instruction::new_with_bytes(token_authority_handshake_interface::id(), &[0], vec![]);
    mollusk.process_and_validate_instruction(
        &instruction,
        &[],
        &[Check::err(ProgramError::InvalidInstructionData)],
    );
}
