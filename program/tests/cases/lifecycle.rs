//! Lifecycle fixtures use the SPL Mint layout: bytes 0..4 are the mint-authority
//! COption tag, 4..36 its pubkey, 46..50 the freeze-authority tag, and 50..82 its
//! pubkey. PDA interface 0 selects SetAuthority; raw types 0/1 select mint/freeze.

use {
    crate::helpers::*,
    mollusk_svm::result::Check,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    solana_rent::Rent,
    test_case::test_matrix,
    token_authority_handshake_interface::{
        ID, MIN_COOLING,
        error::HandshakeError as Error,
        events::HandshakeEvent,
        pda::find_handshake_pda,
        state::{Handshake, INTERFACE_GROUP, INTERFACE_METADATA, MODE_RENOUNCE, MODE_TRANSFER},
    },
};

#[test_matrix([TOKEN, TOKEN_2022])]
fn transfer_lifecycle(mint_program: Address) {
    for raw_type in [0, 1] {
        let mut s = Scenario::new(mint_program);
        s.args.raw_type = raw_type;
        s.record = find_handshake_pda(&s.mint, 0, raw_type).0;
        let original_mint = s.account(s.mint);
        let payer_before = s.account(s.payer).lamports;
        s.propose();
        assert_eq!(s.account(s.mint), original_mint);
        let state = s.state();
        assert_eq!(
            state,
            Handshake {
                discriminator: 1, // Handshake account discriminator.
                bump: find_handshake_pda(&s.mint, 0, raw_type).1,
                interface: 0,
                raw_type,
                mode: MODE_TRANSFER,
                acknowledged: 0,
                padding: [0; 2],
                mint: s.mint,
                token_program: mint_program,
                proposer: s.holder,
                receiver: s.receiver,
                rent_payer: s.payer,
                not_before: 0i64.to_le_bytes(), // No earliest-execution constraint.
                expires_at: (NOW + DAY).to_le_bytes(),
                created_slot: SLOT.to_le_bytes(),
            }
        );
        assert_eq!(s.account(s.record).owner, ID);
        assert_eq!(
            s.account(s.record).lamports,
            Rent::default().minimum_balance(Handshake::LEN)
        );
        s.run(&s.execute_ix(), Err(Error::NotAcknowledged.into()));
        s.acknowledge();
        let mut acknowledged = state;
        acknowledged.acknowledged = 1;
        assert_eq!(s.state(), acknowledged);
        s.run(&s.acknowledge_ix(), Err(Error::AlreadyAcknowledged.into()));
        s.run(&s.execute_ix(), Ok(()));
        let mut expected = original_mint;
        // This test covers MintTokens (raw_type 0) and FreezeAccount (raw_type 1).
        // Their 32-byte pubkeys start at Mint offsets 4 and 50, respectively,
        // immediately after each authority's four-byte COption tag.
        let offset: usize = if raw_type == 0 { 4 } else { 50 };
        expected.data[offset..offset.checked_add(32).unwrap()].copy_from_slice(s.receiver.as_ref());
        assert_eq!(s.account(s.mint), expected);
        s.assert_closed(payer_before);
        s.run(&s.execute_ix(), Err(ProgramError::IllegalOwner));
    }
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn renounce_requires_cooling_and_is_irreversible(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    s.args.receiver = None;
    s.args.not_before = NOW + MIN_COOLING;
    s.args.expires_at = NOW + 2 * DAY;
    s.propose();
    assert_eq!(s.state().mode, MODE_RENOUNCE);
    assert_eq!(s.state().receiver, Address::default());
    s.run(&s.acknowledge_ix(), Err(Error::NotTransfer.into()));
    s.run(&s.execute_ix(), Err(Error::TooEarly.into()));
    s.time(NOW + MIN_COOLING);
    s.run(&s.execute_ix(), Ok(()));
    // None is a zero four-byte COption tag; stale pubkey bytes are unspecified.
    assert_eq!(&s.account(s.mint).data[..4], &[0; 4]);
    s.args.receiver = Some(s.receiver);
    s.args.not_before = 0;
    // SPL Token FixedSupply. A cleared mint authority cannot be restored.
    s.run(&s.propose_ix(), Err(ProgramError::Custom(5)));
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn stale_holder_and_stale_slot(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    s.propose();
    s.acknowledge();
    // Token instruction 6 = SetAuthority, authority type 0 = MintTokens,
    // one-byte option tag 1 = Some; the new 32-byte pubkey follows.
    let mut raw_change = vec![6, 0, 1];
    raw_change.extend_from_slice(s.receiver.as_ref());
    let raw_change = Instruction::new_with_bytes(
        mint_program,
        &raw_change,
        vec![
            AccountMeta::new(s.mint, false),
            AccountMeta::new_readonly(s.holder, true),
        ],
    );
    s.run(&raw_change, Ok(()));
    // TokenError::OwnerMismatch (4): the proposer no longer holds the authority.
    s.run(&s.execute_ix(), Err(ProgramError::Custom(4)));
    s.run(&s.cancel_ix(), Err(ProgramError::Custom(4)));
    let stale_ack = s.acknowledge_ix();
    let stale_execute = s.execute_ix();
    let mut cancel = s.cancel_ix();
    // Cancel account 0 is current_authority; the new holder may clear the record.
    cancel.accounts[0].pubkey = s.receiver;
    let result = s.run(&cancel, Ok(()));
    let HandshakeEvent::Cancelled(event) = super::events::emitted(&result) else {
        panic!("expected Cancelled")
    };
    assert_eq!(event.cancelled_by, s.receiver);
    s.holder = s.receiver;
    s.receiver = Address::new_unique();
    s.args.receiver = Some(s.receiver);
    s.ctx.mollusk.sysvars.clock.slot = SLOT + 1;
    s.propose();
    s.run(&stale_ack, Err(Error::ProposalMismatch.into()));
    s.run(&stale_execute, Err(Error::ProposalMismatch.into()));
    // Cancel contains only instruction discriminator 3, with no slot argument.
    // It can therefore clear a later proposal.
    assert_eq!(cancel.data, vec![3]);
    s.run(&cancel, Ok(()));
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn acknowledge_then_execute_instruction_chain(mint_program: Address) {
    let s = Scenario::new(mint_program);
    s.propose();
    // Mollusk chains prove sequential instruction semantics. Signed transaction
    // atomicity tests with LiteSVM are deferred to the client layer.
    s.ctx.process_and_validate_instruction_chain(&[
        (&s.acknowledge_ix(), &[Check::success()]),
        (&s.execute_ix(), &[Check::success()]),
    ]);
    assert_eq!(&s.account(s.mint).data[4..36], s.receiver.as_ref());
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn holder_can_also_pay_rent(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    s.payer = s.holder;
    s.store(s.holder, wallet(10_000_000));
    s.propose();
    s.acknowledge();
    s.run(&s.execute_ix(), Ok(()));
    s.assert_closed(10_000_000);
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn pda_holder_and_receiver_sign_through_caller(mint_program: Address) {
    // Arbitrary fixed ID for the test-only caller, not a deployed program ID.
    let caller = Address::new_from_array([9; 32]);
    let (authority, bump) = Address::find_program_address(&[b"authority"], &caller);
    for receiver_role in [false, true] {
        let mut s = Scenario::new(mint_program);
        s.ctx.mollusk.add_program(&caller, "handshake_test_caller");
        s.store(authority, wallet(1_000_000));
        if receiver_role {
            s.receiver = authority;
            s.args.receiver = Some(authority);
        } else {
            s.holder = authority;
            s.store(s.mint, mint(mint_program, authority));
        }
        let wrap = |mut ix: Instruction, sign: bool| {
            for account in &mut ix.accounts {
                if account.pubkey == authority {
                    account.is_signer = false;
                }
            }
            let mut accounts = vec![
                AccountMeta::new_readonly(ID, false),
                AccountMeta::new_readonly(authority, false),
            ];
            accounts.extend(ix.accounts);
            // Test caller ABI: signer-seeds flag (0/1), PDA bump, then inner data.
            let mut data = vec![u8::from(sign), bump];
            data.extend(ix.data);
            Instruction::new_with_bytes(caller, &data, accounts)
        };
        if receiver_role {
            s.propose();
            s.assert_rejected(&wrap(s.acknowledge_ix(), false));
            s.run(&wrap(s.acknowledge_ix(), true), Ok(()));
            s.run(&s.execute_ix(), Ok(()));
        } else {
            s.assert_rejected(&wrap(s.propose_ix(), false));
            s.run(&wrap(s.propose_ix(), true), Ok(()));
            s.run(&wrap(s.cancel_ix(), true), Ok(()));
            s.run(&wrap(s.propose_ix(), true), Ok(()));
            s.acknowledge();
            s.run(&wrap(s.execute_ix(), true), Ok(()));
        }
        assert_eq!(&s.account(s.mint).data[4..36], s.receiver.as_ref());
    }
}

#[test_matrix([TOKEN, TOKEN_2022], [TOKEN, TOKEN_2022])]
fn multisig_holder_propose_execute_cancel(mint_program: Address, multisig_owner: Address) {
    for cancel in [false, true] {
        let s = Scenario::new(mint_program);
        let members = [Address::new_unique(), Address::new_unique()];
        // A 2-of-2 multisig must reject the first member's signature alone.
        s.store(s.holder, multisig(multisig_owner, 2, &members));
        let mut propose = s.propose_ix();
        // Account 0 is current_authority; only its multisig members sign.
        propose.accounts[0].is_signer = false;
        propose
            .accounts
            .push(AccountMeta::new_readonly(members[0], true));
        s.run(&propose, Err(ProgramError::MissingRequiredSignature));
        propose.accounts.push(AccountMeta::new(members[1], true));
        // Twelve unrelated accounts exceed the native multisig's 11-member
        // limit; forwarding must still allow them and preserve writable members.
        for _ in 0..12 {
            propose
                .accounts
                .push(AccountMeta::new_readonly(Address::new_unique(), false));
        }
        let result = s.run(&propose, Ok(()));
        // Record creation, Token holder proof, then the event self-CPI.
        assert_eq!(result.inner_instructions.len(), 3);
        s.acknowledge();
        let mut close = if cancel {
            s.cancel_ix()
        } else {
            s.execute_ix()
        };
        close.accounts[0].is_signer = false;
        // Propose has eight fixed accounts: member 0 is at index 8, member 1 at 9.
        // Forward just the first member, then append the second and all extras.
        close.accounts.extend_from_slice(&propose.accounts[8..9]);
        s.run(&close, Err(ProgramError::MissingRequiredSignature));
        close.accounts.extend_from_slice(&propose.accounts[9..]);
        s.run(&close, Ok(()));
        let expected = if cancel { s.holder } else { s.receiver };
        assert_eq!(&s.account(s.mint).data[4..36], expected.as_ref());
    }
}

#[test_matrix([INTERFACE_METADATA, INTERFACE_GROUP])]
fn metadata_and_group_real_cpi_lifecycle(interface: u8) {
    for renounce in [false, true] {
        let mut s = extension_scenario(interface);
        if renounce {
            s.args.receiver = None;
            s.args.not_before = NOW + MIN_COOLING;
            s.args.expires_at = NOW + 2 * DAY;
        }
        let before = s.account(s.mint);
        let mut wrong = s.propose_ix();
        wrong.accounts[0].pubkey = Address::new_unique();
        s.assert_rejected(&wrong);
        s.propose();
        assert_eq!(s.account(s.mint), before);
        s.run(&s.cancel_ix(), Ok(()));
        assert_eq!(s.account(s.mint), before);
        s.propose();
        if renounce {
            s.time(NOW + MIN_COOLING);
        } else {
            s.acknowledge();
        }
        s.run(&s.execute_ix(), Ok(()));
        let mut expected = before;
        // First TLV value starts after the 166-byte extended-Mint prefix and
        // four-byte TLV header. Its first 32 bytes are the update authority;
        // all-zero OptionalNonZeroPubkey encodes None for renouncement.
        expected.data[170..202].copy_from_slice(if renounce {
            &[0; 32]
        } else {
            s.receiver.as_ref()
        });
        assert_eq!(s.account(s.mint), expected);
    }
}

#[test_matrix([false, true])]
fn close_mint_authority_and_closed_mint_recovery(decline: bool) {
    let mut s = Scenario::new(TOKEN_2022);
    s.args.raw_type = 6; // AuthorityType::CloseMint.
    s.record = find_handshake_pda(&s.mint, 0, 6).0;
    // ExtensionType::MintCloseAuthority has TLV type 3 and stores a 32-byte key.
    s.store(s.mint, extension_mint(&s, 3, s.holder.as_ref()));
    s.propose();
    s.acknowledge();
    s.run(&s.execute_ix(), Ok(()));
    // Close authority occupies the first TLV value: 166 + 4 header bytes.
    assert_eq!(&s.account(s.mint).data[170..202], s.receiver.as_ref());
    // Leave a separate mint-authority proposal open, then really close the mint.
    s.args.raw_type = 0;
    s.record = find_handshake_pda(&s.mint, 0, 0).0;
    s.propose();
    let close_mint = Instruction::new_with_bytes(
        TOKEN_2022,
        &[9], // TokenInstruction::CloseAccount, also used to close eligible mints.
        vec![
            AccountMeta::new(s.mint, false),
            AccountMeta::new(s.receiver, false),
            AccountMeta::new_readonly(s.receiver, true),
        ],
    );
    s.run(&close_mint, Ok(()));
    assert_eq!(s.account(s.mint).lamports, 0);
    s.assert_rejected(&s.cancel_ix());
    if decline {
        s.run(&s.decline_ix(), Ok(()));
    } else {
        s.time(NOW + DAY + 1);
        s.run(&s.expire_ix(), Ok(()));
    }
    assert_eq!(s.account(s.record).lamports, 0);
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn decline_stale_authority_and_reject_delayed_refusal(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    s.propose();
    let stale_decline = s.decline_ix();
    let next_holder = Address::new_unique();
    // SetAuthority / MintTokens / Some(next_holder).
    let mut data = vec![6, 0, 1];
    data.extend_from_slice(next_holder.as_ref());
    s.run(
        &Instruction::new_with_bytes(
            mint_program,
            &data,
            vec![
                AccountMeta::new(s.mint, false),
                AccountMeta::new_readonly(s.holder, true),
            ],
        ),
        Ok(()),
    );
    let mint_before = s.account(s.mint);
    s.run(&stale_decline, Ok(()));
    assert_eq!(s.account(s.mint), mint_before);
    // A later proposal uses the same PDA and receiver, but a different slot.
    s.holder = next_holder;
    s.ctx.mollusk.sysvars.clock.slot = SLOT + 1;
    s.propose();
    s.run(&stale_decline, Err(Error::ProposalMismatch.into()));
    let mut current = s.decline_ix();
    current.data[1..].copy_from_slice(&(SLOT + 1).to_le_bytes());
    s.run(&current, Ok(()));
}

#[test_matrix([false, true])]
fn first_close_wins_between_decline_and_execute(decline_first: bool) {
    let s = Scenario::new(TOKEN);
    s.propose();
    s.acknowledge();
    let (first, second) = if decline_first {
        (s.decline_ix(), s.execute_ix())
    } else {
        (s.execute_ix(), s.decline_ix())
    };
    s.run(&first, Ok(()));
    s.run(&second, Err(ProgramError::IllegalOwner));
    s.run(&s.decline_ix(), Err(ProgramError::IllegalOwner));
    let expected_holder = if decline_first { s.holder } else { s.receiver };
    assert_eq!(&s.account(s.mint).data[4..36], expected_holder.as_ref());
}

#[test_matrix([false, true])]
fn first_close_wins_between_decline_and_expire(decline_first: bool) {
    let mut s = Scenario::new(TOKEN);
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    s.time(NOW + DAY + 1);
    let (first, second) = if decline_first {
        (s.decline_ix(), s.expire_ix())
    } else {
        (s.expire_ix(), s.decline_ix())
    };
    s.run(&first, Ok(()));
    s.run(&second, Err(ProgramError::IllegalOwner));
    s.assert_closed(payer_before);
}
