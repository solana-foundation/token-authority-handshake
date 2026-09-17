use pinocchio::{AccountView, Address, ProgramResult, error::ProgramError};

/// Stub: no instruction is implemented yet.
#[inline(always)]
pub fn process_instruction(
    _program_id: &Address,
    _accounts: &mut [AccountView],
    _instruction_data: &[u8],
) -> ProgramResult {
    Err(ProgramError::InvalidInstructionData)
}
