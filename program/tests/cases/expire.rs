use {
    crate::helpers::*, solana_address::Address, test_case::test_matrix,
    token_authority_handshake_interface::error::HandshakeError as Error,
};

#[test_matrix([TOKEN, TOKEN_2022])]
fn permissionless_refund_without_mint(mint_program: Address) {
    let mut s = Scenario::new(mint_program);
    let payer_before = s.account(s.payer).lamports;
    s.propose();
    s.time(NOW + DAY);
    s.run(&s.expire_ix(), Err(Error::NotExpired.into()));
    s.time(NOW + DAY + 1);
    let mut wrong = s.expire_ix();
    wrong.accounts[1].pubkey = s.receiver;
    s.run(&wrong, Err(Error::RentPayerMismatch.into()));
    // Expiry works without a mint, token program, or signer.
    s.store(s.mint, solana_account::Account::default());
    s.run(&s.expire_ix(), Ok(()));
    s.assert_closed(payer_before);
}
