use {
    crate::helpers::*,
    solana_address::Address,
    test_case::test_matrix,
    token_authority_handshake_interface::{MAX_WINDOW, error::HandshakeError as Error},
};

#[test_matrix([TOKEN, TOKEN_2022], [false, true])]
fn execution_window_boundaries(mint_program: Address, renounce: bool) {
    for expiry in [NOW + 1, NOW + MAX_WINDOW] {
        let mut s = Scenario::new(mint_program);
        if renounce {
            s.args.receiver = None;
        }
        s.args.expires_at = expiry;
        s.propose();
        s.time(expiry);
        if !renounce {
            s.acknowledge();
        }
        s.run(&s.execute_ix(), Ok(()));
    }
    let mut s = Scenario::new(mint_program);
    if renounce {
        s.args.receiver = None;
    }
    s.args.not_before = NOW + 10;
    s.propose();
    if !renounce {
        s.acknowledge();
    }
    s.time(NOW + 9);
    s.run(&s.execute_ix(), Err(Error::TooEarly.into()));
    s.time(NOW + 10);
    s.run(&s.execute_ix(), Ok(()));
    let mut s = Scenario::new(mint_program);
    if renounce {
        s.args.receiver = None;
    }
    s.propose();
    s.time(NOW + DAY + 1);
    s.run(&s.execute_ix(), Err(Error::Expired.into()));
}

#[test_matrix([TOKEN, TOKEN_2022])]
fn reject_different_proposer(mint_program: Address) {
    let s = Scenario::new(mint_program);
    s.propose();
    s.acknowledge();
    let mut ix = s.execute_ix();
    ix.accounts[0].pubkey = s.receiver;
    s.run(&ix, Err(Error::ProposerMismatch.into()));
}
