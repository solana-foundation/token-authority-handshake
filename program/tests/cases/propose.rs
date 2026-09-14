use {
    crate::helpers::*,
    solana_address::Address,
    solana_program_error::ProgramError,
    solana_rent::Rent,
    test_case::test_matrix,
    token_authority_handshake_interface::{
        MAX_WINDOW, MIN_COOLING,
        error::HandshakeError as Error,
        pda::find_handshake_pda,
        state::{INTERFACE_GROUP, INTERFACE_METADATA},
    },
};

#[test_matrix([TOKEN, TOKEN_2022])]
fn prefunded_record_and_failed_holder_proof(mint_program: Address) {
    let rent = Rent::default().minimum_balance(192);
    for funding in [0, 1, rent, rent.checked_add(1).unwrap()] {
        let s = Scenario::new(mint_program);
        s.store(s.record, wallet(funding));
        let before = s.account(s.payer).lamports;
        let mut bad = s.propose_ix();
        bad.accounts[0].pubkey = s.receiver;
        s.run(&bad, Err(ProgramError::Custom(4)));
        s.propose();
        assert_eq!(s.account(s.record).lamports, rent.max(funding));
        assert_eq!(
            s.account(s.payer).lamports,
            before.checked_sub(rent.saturating_sub(funding)).unwrap()
        );
        s.run(&s.propose_ix(), Err(ProgramError::Custom(0)));
        s.run(&s.cancel_ix(), Ok(()));
        s.assert_closed(before.checked_add(funding).unwrap());
    }
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn bad_dispatch_receiver_and_mint(mint_program: Address) {
    for (interface, raw_type, error) in [
        (3, 0, Error::InvalidInterface),
        (1, 1, Error::InvalidInterface),
        (2, 1, Error::InvalidInterface),
        (0, 2, Error::UnsupportedAuthorityType),
        (0, 3, Error::UnsupportedAuthorityType),
    ] {
        let mut s = Scenario::new(mint_program);
        s.args.interface = interface;
        s.args.raw_type = raw_type;
        s.run(&s.propose_ix(), Err(error.into()));
    }
    for zero in [false, true] {
        let mut s = Scenario::new(mint_program);
        s.args.receiver = Some(if zero { Address::default() } else { s.holder });
        s.run(&s.propose_ix(), Err(Error::InvalidReceiver.into()));
    }
    for len in [0, 81, 83, 165, 355] {
        let s = Scenario::new(mint_program);
        let mut account = s.account(s.mint);
        account.data.resize(len, 0);
        s.store(s.mint, account);
        s.run(&s.propose_ix(), Err(Error::InvalidMint.into()));
    }
    for offset in [0, 45, 46] {
        let s = Scenario::new(mint_program);
        let mut account = s.account(s.mint);
        account.data[offset] = 2;
        s.store(s.mint, account);
        s.run(&s.propose_ix(), Err(Error::InvalidMint.into()));
    }
    let s = Scenario::new(mint_program);
    let mut ix = s.propose_ix();
    ix.accounts[4].pubkey = if mint_program == TOKEN {
        TOKEN_2022
    } else {
        TOKEN
    };
    s.run(&ix, Err(Error::InvalidTokenProgram.into()));
    let mut ix = s.propose_ix();
    ix.accounts[3].pubkey = s.receiver;
    s.run(&ix, Err(Error::InvalidHandshakeAccount.into()));
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn invalid_windows_and_cooling(mint_program: Address) {
    for (start, end) in [
        (0, NOW),
        (0, NOW - 1),
        (0, NOW + MAX_WINDOW + 1),
        (NOW - 1, NOW + DAY),
        (NOW + DAY, NOW + DAY),
        (NOW + DAY + 1, NOW + DAY),
    ] {
        let mut s = Scenario::new(mint_program);
        s.args.not_before = start;
        s.args.expires_at = end;
        s.run(&s.propose_ix(), Err(Error::InvalidWindow.into()));
    }
    let mut s = Scenario::new(mint_program);
    s.args.receiver = None;
    s.args.not_before = NOW + MIN_COOLING - 1;
    s.args.expires_at = NOW + 2 * DAY;
    s.run(&s.propose_ix(), Err(Error::CoolingPeriodTooShort.into()));
    s.time(i64::MAX);
    s.run(&s.propose_ix(), Err(ProgramError::ArithmeticOverflow));
}

#[test_matrix([INTERFACE_METADATA, INTERFACE_GROUP])]
fn metadata_and_group_require_token_2022_extension(interface: u8) {
    let mut legacy = Scenario::new(TOKEN);
    legacy.args.interface = interface;
    legacy.run(&legacy.propose_ix(), Err(Error::InvalidTokenProgram.into()));
    let mut missing = Scenario::new(TOKEN_2022);
    missing.args.interface = interface;
    missing.record = find_handshake_pda(&missing.mint, interface, 0).0;
    missing.assert_rejected(&missing.propose_ix());
}
