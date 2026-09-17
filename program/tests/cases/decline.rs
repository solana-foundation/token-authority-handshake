use {
    crate::helpers::*,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    test_case::test_matrix,
    token_authority_handshake_interface::{
        ID, MIN_COOLING,
        error::HandshakeError as Error,
        state::{INTERFACE_GROUP, INTERFACE_METADATA},
    },
};

#[test_matrix([TOKEN, TOKEN_2022], [false, true], [NOW, NOW + DAY, NOW + DAY + 1])]
fn closes_pending_or_acknowledged_transfer_at_any_time(
    mint_program: Address,
    acknowledged: bool,
    now: i64,
) {
    let mut s = Scenario::new(mint_program);
    s.args.not_before = NOW + 10;
    let mint_before = s.account(s.mint);
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    if acknowledged {
        s.acknowledge();
    }
    // Extra funds sent to the record are refunded along with its rent.
    let mut record = s.account(s.record);
    record.lamports = record.lamports.checked_add(123).unwrap();
    s.store(s.record, record);
    s.time(now);
    let result = s.run(&s.decline_ix(), Ok(()));
    assert_eq!(result.inner_instructions.len(), 1);
    s.assert_closed(payer_before.checked_add(123).unwrap());
    assert_eq!(s.account(s.mint), mint_before);
}

#[test]
fn binds_receiver_signature_slot_and_rent_payer() {
    let s = Scenario::new(TOKEN);
    s.propose();
    let mut ix = s.decline_ix();
    ix.accounts[0].is_signer = false;
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    for (index, error) in [(0, Error::ReceiverMismatch), (2, Error::RentPayerMismatch)] {
        let mut ix = s.decline_ix();
        ix.accounts[index].pubkey = s.holder;
        s.run(&ix, Err(error.into()));
    }
    let mut ix = s.decline_ix();
    ix.data[1..].copy_from_slice(&(SLOT + 1).to_le_bytes());
    s.run(&ix, Err(Error::ProposalMismatch.into()));
    for (index, address) in [(1, s.record), (2, s.payer)] {
        let mut ix = s.decline_ix();
        assert_eq!(ix.accounts[index].pubkey, address);
        ix.accounts[index].is_writable = false;
        s.assert_rejected(&ix);
    }
}

#[test]
fn rejects_renounce() {
    let mut s = Scenario::new(TOKEN);
    s.args.receiver = None;
    s.args.not_before = NOW + MIN_COOLING;
    s.args.expires_at = NOW + 2 * DAY;
    s.propose();
    s.run(&s.decline_ix(), Err(Error::NotTransfer.into()));
}

#[test_matrix([TOKEN, TOKEN_2022], [TOKEN, TOKEN_2022])]
fn native_multisig_requires_threshold_to_close(mint_program: Address, multisig_owner: Address) {
    let s = Scenario::new(mint_program);
    let members = [Address::new_unique(), Address::new_unique()];
    s.store(s.receiver, multisig(multisig_owner, 2, &members));
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    let mint_before = s.account(s.mint);
    let mut ix = s.decline_ix();
    ix.accounts[0].is_signer = false;
    ix.accounts
        .push(AccountMeta::new_readonly(members[0], true));
    s.run(&ix, Err(ProgramError::MissingRequiredSignature));
    ix.accounts
        .push(AccountMeta::new_readonly(members[1], true));
    s.run(&ix, Ok(()));
    s.assert_closed(payer_before);
    assert_eq!(s.account(s.mint), mint_before);
}

#[test_matrix([INTERFACE_METADATA, INTERFACE_GROUP])]
fn metadata_and_group_require_direct_receiver(interface: u8) {
    let s = extension_scenario(interface);
    let mint_before = s.account(s.mint);
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    let receiver = s.account(s.receiver);
    for multisig_owner in [TOKEN, TOKEN_2022] {
        s.store(s.receiver, multisig(multisig_owner, 1, &[s.holder]));
        let mut ix = s.decline_ix();
        ix.accounts.push(AccountMeta::new_readonly(s.holder, true));
        s.run(&ix, Err(Error::InvalidMultisig.into()));
    }
    s.store(s.receiver, receiver);
    s.run(&s.decline_ix(), Ok(()));
    s.assert_closed(payer_before);
    assert_eq!(s.account(s.mint), mint_before);
}

#[test]
fn pda_receiver_signs_through_caller() {
    let mut s = Scenario::new(TOKEN);
    let caller = Address::new_from_array([9; 32]);
    let (receiver, bump) = Address::find_program_address(&[b"authority"], &caller);
    s.ctx.mollusk.add_program(&caller, "handshake_test_caller");
    s.receiver = receiver;
    s.args.receiver = Some(receiver);
    s.store(receiver, wallet(1_000_000));
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    let mut decline = s.decline_ix();
    decline.accounts[0].is_signer = false;
    let mut accounts = vec![
        AccountMeta::new_readonly(ID, false),
        AccountMeta::new_readonly(receiver, false),
    ];
    accounts.extend(decline.accounts);
    // Caller ABI: signer-seeds flag, bump, then inner instruction data.
    let mut data = vec![0, bump];
    data.extend(decline.data);
    let mut ix = Instruction::new_with_bytes(caller, &data, accounts);
    s.assert_rejected(&ix);
    ix.data[0] = 1;
    s.run(&ix, Ok(()));
    s.assert_closed(payer_before);
}

#[test]
fn receiver_can_also_be_rent_payer() {
    let mut s = Scenario::new(TOKEN);
    s.payer = s.receiver;
    s.store(s.payer, wallet(10_000_000));
    s.propose();
    s.run(&s.decline_ix(), Ok(()));
    s.assert_closed(10_000_000);
}
