use {
    crate::helpers::*,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    test_case::test_matrix,
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        state::{INTERFACE_GROUP, INTERFACE_METADATA},
    },
};

#[test_matrix([TOKEN, TOKEN_2022], [TOKEN, TOKEN_2022])]
fn multisig_receiver_requires_members_even_when_account_signs(
    mint_program: Address,
    multisig_owner: Address,
) {
    let s = Scenario::new(mint_program);
    let members = [
        Address::new_unique(),
        Address::new_unique(),
        Address::new_unique(),
    ];
    s.store(s.receiver, multisig(multisig_owner, 2, &members));
    s.propose();
    // The original account-creation key is still usable, but it does not
    // authorize an authority held by the multisig.
    let mut ix = s.acknowledge_ix();
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts[0].is_signer = false;
    ix.accounts
        .push(AccountMeta::new_readonly(members[0], true));
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts
        .push(AccountMeta::new_readonly(members[0], true));
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts
        .push(AccountMeta::new_readonly(members[1], false));
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts.last_mut().unwrap().is_signer = true;
    ix.accounts
        .push(AccountMeta::new_readonly(Address::new_unique(), true));
    s.run(&ix, Ok(()));
    s.run(&s.execute_ix(), Ok(()));
    assert_eq!(&s.account(s.mint).data[4..36], s.receiver.as_ref());
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn multisig_rejects_unsigned_member_when_threshold_is_met(multisig_owner: Address) {
    let s = Scenario::new(TOKEN);
    let members = [Address::new_unique(), Address::new_unique()];
    s.store(s.receiver, multisig(multisig_owner, 1, &members));
    s.propose();
    let mut ix = s.acknowledge_ix();
    ix.accounts[0].is_signer = false;
    ix.accounts.extend([
        AccountMeta::new_readonly(members[0], true),
        AccountMeta::new_readonly(members[1], false),
    ]);
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    // Member 0 alone satisfies the threshold; the extra unsigned member fails.
    ix.accounts.pop();
    s.run(&ix, Ok(()));
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn multisig_structure_and_duplicate_member_positions(mint_program: Address) {
    let member = Address::new_unique();
    // Multisig starts with three bytes: [required signatures (m), members (n),
    // is_initialized]. Valid values satisfy 1 <= m <= n <= 11 and initialized = 1.
    for header in [
        [0, 1, 1],  // Zero signature threshold.
        [1, 0, 1],  // No members.
        [2, 1, 1],  // Threshold exceeds the member count.
        [1, 12, 1], // Member count exceeds the 11-key capacity.
        [1, 1, 0],  // Uninitialized account.
        [1, 1, 2],  // Invalid boolean encoding.
    ] {
        let s = Scenario::new(mint_program);
        let mut receiver = multisig(mint_program, 1, &[member]);
        receiver.data[..3].copy_from_slice(&header);
        s.store(s.receiver, receiver);
        s.propose();
        s.run(&s.acknowledge_ix(), Err(Error::InvalidMultisig.into()));
    }
    let s = Scenario::new(mint_program);
    // A 2-of-2 multisig with the same key in both stored positions: one signer
    // satisfies both positions, matching the token program's counting rules.
    s.store(s.receiver, multisig(mint_program, 2, &[member, member]));
    s.propose();
    let mut ix = s.acknowledge_ix();
    // Account 0 is the receiver multisig itself; only its member signs.
    ix.accounts[0].is_signer = false;
    ix.accounts.push(AccountMeta::new_readonly(member, true));
    s.run(&ix, Ok(()));
    s.run(&s.execute_ix(), Ok(()));
    // The same repeated stored key also satisfies the token program's
    // threshold, confirming its positional counting semantics.
    let raw = Instruction::new_with_bytes(
        mint_program,
        &[6, 0, 0], // SetAuthority (6), MintTokens (0), new authority = None (0).
        vec![
            AccountMeta::new(s.mint, false),
            AccountMeta::new_readonly(s.receiver, false),
            AccountMeta::new_readonly(member, true),
        ],
    );
    s.run(&raw, Ok(()));
    // Mint bytes 0..4 hold the four-byte COption tag; all zeros means None.
    assert_eq!(&s.account(s.mint).data[..4], &[0; 4]);
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn non_token_owned_355_byte_receiver_is_a_direct_signer(mint_program: Address) {
    let s = Scenario::new(mint_program);
    s.store(s.receiver, multisig(Address::new_unique(), 0, &[]));
    s.propose();
    let mut ix = s.acknowledge_ix();
    ix.accounts[0].is_signer = false;
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    s.acknowledge();
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn reject_expired_proposal(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    s.propose();
    s.time(NOW + DAY + 1);
    s.run(&s.acknowledge_ix(), Err(Error::Expired.into()));
}

#[test_matrix([INTERFACE_METADATA, INTERFACE_GROUP])]
fn metadata_and_group_reject_multisig_receivers(interface: u8) {
    for multisig_owner in [TOKEN, TOKEN_2022] {
        let s = extension_scenario(interface);
        s.store(s.receiver, multisig(multisig_owner, 1, &[s.holder]));
        s.propose();
        let mut ix = s.acknowledge_ix();
        ix.accounts.push(AccountMeta::new_readonly(s.holder, true));
        s.run(&ix, Err(Error::InvalidMultisig.into()));
    }
}
