use {
    crate::helpers::*, solana_address::Address, test_case::test_matrix,
    token_authority_handshake_interface::error::HandshakeError as Error,
};

#[test_matrix([TOKEN, TOKEN_2022], [false, true])]
fn refund_recorded_payer_after_expiry(mint_program: Address, acknowledged: bool) {
    let mut s = Scenario::new(mint_program);
    let payer_before = s.account(s.payer).lamports;
    let mint_before = s.account(s.mint);
    s.propose();
    if acknowledged {
        s.acknowledge();
    }
    let mut wrong = s.cancel_ix();
    wrong.accounts[3].pubkey = s.receiver;
    s.run(&wrong, Err(Error::RentPayerMismatch.into()));
    s.time(NOW + DAY + 1);
    s.run(&s.cancel_ix(), Ok(()));
    s.assert_closed(payer_before);
    assert_eq!(s.account(s.mint), mint_before);
}
