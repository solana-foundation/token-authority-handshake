use {
    crate::helpers::*, solana_address::Address, solana_instruction::AccountMeta,
    solana_program_error::ProgramError, std::collections::HashSet,
    token_authority_handshake_interface::error::HandshakeError as Error,
};

#[derive(Debug, bolero::TypeGenerator)]
struct Proof {
    threshold: u8,
    member_count: u8,
    initialized: bool,
    members: [u8; 11],
    signers: [(u8, bool); 16],
    signer_count: u8,
    receiver_signs: bool,
    token_2022_owner: bool,
}

#[test]
fn receiver_multisig_fuzz() {
    // Reuse loaded ELFs; restore the complete account snapshot before every call,
    // including Bolero's retries when shrinking a failing input.
    let s = std::panic::AssertUnwindSafe(Scenario::new(TOKEN));
    s.propose();
    let pending = s.ctx.account_store.borrow().clone();
    let payer_before = s.account(s.payer).lamports;
    let rent = s.account(s.record).lamports;
    let keys: [Address; 5] = std::array::from_fn(|_| Address::new_unique());

    bolero::check!()
        .with_type::<Proof>()
        .with_iterations(1_000)
        .for_each(|proof| {
            let s = &*s;
            // Include invalid 0/12 boundaries. A small key pool deliberately
            // produces duplicate stored positions and repeated account metas.
            let m = proof.threshold % 13;
            let n = proof.member_count % 13;
            let members = proof.members.map(|key| keys[usize::from(key % 4)]);
            let signers: Vec<_> = proof
                .signers
                .iter()
                .take(usize::from(proof.signer_count % 17))
                .map(|&(key, signed)| AccountMeta::new_readonly(keys[usize::from(key % 5)], signed))
                .collect();

            // Independent, set-based oracle: the runtime unions signer flags
            // for repeated account keys; the threshold counts stored positions.
            // The fifth key is an unrelated account and never counts as a member.
            let supplied: HashSet<_> = signers.iter().map(|meta| meta.pubkey).collect();
            let signed: HashSet<_> = signers
                .iter()
                .filter(|meta| meta.is_signer)
                .map(|meta| meta.pubkey)
                .collect();
            let expected = if !proof.initialized || !(1..=11).contains(&n) || m == 0 || m > n {
                Err(Error::InvalidMultisig.into())
            } else {
                let active = &members[..usize::from(n)];
                let unsigned_member = active
                    .iter()
                    .any(|key| supplied.contains(key) && !signed.contains(key));
                let votes = active.iter().filter(|key| signed.contains(key)).count();
                if unsigned_member || votes < usize::from(m) {
                    Err(ProgramError::MissingRequiredSignature)
                } else {
                    Ok(())
                }
            };

            for decline in [false, true] {
                *s.ctx.account_store.borrow_mut() = pending.clone();
                let owner = if proof.token_2022_owner {
                    TOKEN_2022
                } else {
                    TOKEN
                };
                let mut receiver = multisig(owner, m, &members);
                receiver.data[..3].copy_from_slice(&[m, n, u8::from(proof.initialized)]);
                s.store(s.receiver, receiver);
                let mut ix = if decline {
                    s.decline_ix()
                } else {
                    s.acknowledge_ix()
                };
                assert_eq!(ix.accounts[0].pubkey, s.receiver);
                ix.accounts[0].is_signer = proof.receiver_signs;
                ix.accounts.extend_from_slice(&signers);
                // Scenario::run also checks all accounts for rollback on errors.
                s.run(&ix, expected.clone());
                assert_eq!(s.account(s.mint), pending[&s.mint]);
                if expected.is_ok() {
                    if decline {
                        s.assert_closed(payer_before.checked_add(rent).unwrap());
                    } else {
                        assert_eq!(s.state().acknowledged, 1);
                    }
                }
            }
        });
}
