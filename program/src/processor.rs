use {
    crate::instructions::{
        acknowledge::process_acknowledge, cancel::process_cancel, decline::process_decline,
        execute::process_execute, expire::process_expire, propose::process_propose,
    },
    pinocchio::{AccountView, Address, ProgramResult, error::ProgramError},
    token_authority_handshake_interface::{ID, instruction::HandshakeInstruction as Instruction},
};

pub fn process_instruction(
    program_id: &Address,
    accounts: &mut [AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    if program_id != &ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    if instruction_data.starts_with(&crate::events::PREFIX) {
        return crate::events::TRANSPORT.process(accounts, instruction_data);
    }
    match Instruction::unpack(instruction_data)? {
        Instruction::Propose {
            interface,
            raw_type,
            receiver,
            not_before,
            expires_at,
        } => process_propose(
            program_id, accounts, interface, raw_type, receiver, not_before, expires_at,
        ),
        Instruction::Acknowledge { created_slot } => {
            process_acknowledge(program_id, accounts, created_slot)
        }
        Instruction::Execute { created_slot } => {
            process_execute(program_id, accounts, created_slot)
        }
        Instruction::Cancel => process_cancel(program_id, accounts),
        Instruction::Expire => process_expire(program_id, accounts),
        Instruction::Decline { created_slot } => {
            process_decline(program_id, accounts, created_slot)
        }
    }
}
