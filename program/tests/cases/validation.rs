use {
    crate::helpers::*,
    solana_address::Address,
    solana_instruction::Instruction,
    solana_program_error::ProgramError,
    test_case::test_matrix,
    token_authority_handshake_interface::{ID, error::HandshakeError as Error},
};

#[test_matrix([TOKEN, TOKEN_2022])]
fn required_signatures_and_record_validation(mint_program: Address) {
    let s = Scenario::new(mint_program);
    for index in [0, 1] {
        let mut ix = s.propose_ix();
        ix.accounts[index].is_signer = false;
        s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    }
    s.propose();
    let mut ix = s.acknowledge_ix();
    ix.accounts[0].is_signer = false;
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts[0].pubkey = s.holder;
    s.run(&ix, Err(Error::ReceiverMismatch.into()));
    s.acknowledge();
    for mut ix in [s.execute_ix(), s.cancel_ix()] {
        ix.accounts[0].is_signer = false;
        s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    }
    let original = s.account(s.record);
    for instruction in [
        s.acknowledge_ix(),
        s.decline_ix(),
        s.execute_ix(),
        s.cancel_ix(),
        s.expire_ix(),
    ] {
        for length in [191, 193] {
            let mut bad = original.clone();
            bad.data.resize(length, 0);
            s.store(s.record, bad);
            s.run(&instruction, Err(Error::InvalidHandshakeAccount.into()));
        }
        let mut bad = original.clone();
        bad.data[0] = 0;
        s.store(s.record, bad);
        s.run(&instruction, Err(Error::InvalidHandshakeAccount.into()));
        let mut bad = original.clone();
        bad.owner = mint_program;
        s.store(s.record, bad);
        s.run(&instruction, Err(ProgramError::IllegalOwner));
    }
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn malformed_instructions_and_missing_accounts(mint_program: Address) {
    let s = Scenario::new(mint_program);
    for mut ix in [
        s.propose_ix(),
        s.acknowledge_ix(),
        s.decline_ix(),
        s.execute_ix(),
        s.cancel_ix(),
        s.expire_ix(),
    ] {
        let valid = ix.data.clone();
        ix.data.push(0);
        s.run(&ix, Err(ProgramError::InvalidInstructionData));
        ix.data = valid;
        for len in 0..ix.accounts.len() {
            let mut short = ix.clone();
            short.accounts.truncate(len);
            s.run(&short, Err(ProgramError::NotEnoughAccountKeys));
        }
    }
    for data in [vec![], vec![5], vec![255], vec![3; 9]] {
        s.run(
            &Instruction::new_with_bytes(ID, &data, vec![]),
            Err(ProgramError::InvalidInstructionData),
        );
    }
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn readonly_mutation_is_rejected_and_rolled_back(mint_program: Address) {
    // A no-op authority CPI need not write the mint, so require rejection only
    // for the payer and record accounts that Propose actually mutates.
    for index in [1, 3] {
        let s = Scenario::new(mint_program);
        let mut ix = s.propose_ix();
        ix.accounts[index].is_writable = false;
        s.assert_rejected(&ix);
    }
    let s = Scenario::new(mint_program);
    s.propose();
    let mut ack = s.acknowledge_ix();
    ack.accounts[1].is_writable = false;
    s.assert_rejected(&ack);
    s.acknowledge();
    for mut ix in [s.cancel_ix(), s.execute_ix()] {
        ix.accounts[3].is_writable = false;
        s.assert_rejected(&ix);
    }
    let mut execute = s.execute_ix();
    assert_eq!(execute.accounts[1].pubkey, s.mint);
    execute.accounts[1].is_writable = false;
    s.assert_rejected(&execute);
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn close_paths_bind_accounts(mint_program: Address) {
    let s = Scenario::new(mint_program);
    s.propose();
    s.acknowledge();
    for instruction in [s.execute_ix(), s.cancel_ix()] {
        for (index, error) in [
            (1, Error::InvalidHandshakeAccount),
            (3, Error::RentPayerMismatch),
            (4, Error::InvalidTokenProgram),
        ] {
            let mut ix = instruction.clone();
            ix.accounts[index].pubkey = s.receiver;
            s.run(&ix, Err(error.into()));
        }
    }
}
