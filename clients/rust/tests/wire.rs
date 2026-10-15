#[path = "../../../interface/tests/fixtures/mod.rs"]
mod fixtures;

use {
    solana_address::Address,
    token_authority_handshake_client::{MAX_WINDOW, accounts::Handshake, instructions::*},
    token_authority_handshake_interface::{ID, pda::EVENT_AUTHORITY},
};

#[test]
fn instruction_builders_match_interface_golden_bytes() {
    // Account addresses are placeholders: this test checks instruction data only.
    let account = Address::new_from_array([1; 32]);
    let created_slot = 0x0807060504030201;
    let propose = Propose {
        event_authority: EVENT_AUTHORITY,
        self_program: ID,
        current_authority: (account, true),
        payer: account,
        mint: account,
        handshake: account,
        token_program: account,
        system_program: account,
    };
    let vectors = [
        (
            "propose_none",
            propose.instruction(ProposeInstructionArgs {
                interface: 0,
                raw_type: 255,
                receiver: None,
                not_before: -1,
                expires_at: 0x0807060504030201,
            }),
        ),
        (
            "propose_some",
            propose.instruction(ProposeInstructionArgs {
                interface: 2,
                raw_type: 0,
                receiver: Some(Address::new_from_array([0x42; 32])),
                not_before: -1,
                expires_at: 0x0807060504030201,
            }),
        ),
        (
            "acknowledge",
            Acknowledge {
                event_authority: EVENT_AUTHORITY,
                self_program: ID,
                receiver: (account, true),
                handshake: account,
            }
            .instruction(AcknowledgeInstructionArgs { created_slot }),
        ),
        (
            "execute",
            Execute {
                event_authority: EVENT_AUTHORITY,
                self_program: ID,
                current_authority: (account, true),
                mint: account,
                handshake: account,
                rent_payer: account,
                token_program: account,
            }
            .instruction(ExecuteInstructionArgs { created_slot }),
        ),
        (
            "cancel",
            Cancel {
                event_authority: EVENT_AUTHORITY,
                self_program: ID,
                current_authority: (account, true),
                mint: account,
                handshake: account,
                rent_payer: account,
                token_program: account,
            }
            .instruction(),
        ),
        (
            "expire",
            Expire {
                event_authority: EVENT_AUTHORITY,
                self_program: ID,
                handshake: account,
                rent_payer: account,
            }
            .instruction(),
        ),
        (
            "decline",
            Decline {
                event_authority: EVENT_AUTHORITY,
                self_program: ID,
                receiver: (account, true),
                handshake: account,
                rent_payer: account,
            }
            .instruction(DeclineInstructionArgs { created_slot }),
        ),
    ];
    for (name, instruction) in vectors {
        assert_eq!(instruction.data, fixtures::bytes(name), "{name}");
    }
}

#[test]
fn handshake_codec_matches_interface_golden_bytes() {
    let expected = Handshake {
        discriminator: 1,
        bump: 254,
        interface: 0,
        raw_type: 255,
        mode: 0,
        acknowledged: 1,
        padding: [0; 2],
        mint: Address::new_from_array([0x11; 32]),
        token_program: Address::new_from_array([0x22; 32]),
        proposer: Address::new_from_array([0x33; 32]),
        receiver: Address::new_from_array([0x44; 32]),
        rent_payer: Address::new_from_array([0x55; 32]),
        not_before: -2,
        expires_at: 0x0807060504030201,
        // Larger than i64::MAX and JavaScript's safe integer range.
        created_slot: 0x8877665544332211,
    };
    let bytes = fixtures::bytes("handshake");
    assert_eq!(Handshake::from_bytes(&bytes).unwrap(), expected);
    assert_eq!(borsh::to_vec(&expected).unwrap(), bytes);
}

#[test]
fn from_account_checks_owner_length_and_discriminator() {
    let bytes = fixtures::bytes("handshake");
    assert_eq!(
        Handshake::from_account(&ID, &bytes).unwrap(),
        Handshake::from_bytes(&bytes).unwrap()
    );
    // System-owned account with plausible bytes, which from_bytes accepts.
    assert!(Handshake::from_account(&Address::default(), &bytes).is_err());
    assert!(Handshake::from_account(&ID, &bytes[..bytes.len() - 1]).is_err());
    assert!(Handshake::from_account(&ID, &[bytes.as_slice(), &[0]].concat()).is_err());
    assert!(Handshake::from_account(&ID, &[]).is_err());
    let mut wrong_discriminator = bytes;
    wrong_discriminator[0] = 0;
    assert!(Handshake::from_account(&ID, &wrong_discriminator).is_err());
}

#[test]
fn from_expected_account_requires_the_intended_authority() {
    let bytes = fixtures::bytes("handshake");
    let record = Handshake::from_account(&ID, &bytes).unwrap();
    let mint = record.mint;
    assert_eq!(
        Handshake::from_expected_account(&ID, &bytes, &mint, 0, 255).unwrap(),
        record
    );
    // A genuine record for another mint, interface or raw type is rejected.
    let other_mint = Address::new_from_array([0x99; 32]);
    assert!(Handshake::from_expected_account(&ID, &bytes, &other_mint, 0, 255).is_err());
    assert!(Handshake::from_expected_account(&ID, &bytes, &mint, 1, 255).is_err());
    assert!(Handshake::from_expected_account(&ID, &bytes, &mint, 0, 0).is_err());
    // The from_account checks still apply.
    assert!(Handshake::from_expected_account(&Address::default(), &bytes, &mint, 0, 255).is_err());
}

#[test]
fn max_window_matches_shared_contract() {
    let values = fixtures::values();
    assert_eq!(MAX_WINDOW, values["max_window"].as_i64().unwrap());
}

#[test]
fn duplicate_proposal_error_decodes_by_name() {
    use {
        num_traits::FromPrimitive, solana_program_error::ProgramError,
        token_authority_handshake_client::errors::TokenAuthorityHandshakeError,
    };
    let error = TokenAuthorityHandshakeError::from_u32(6019).unwrap();
    assert_eq!(error, TokenAuthorityHandshakeError::ProposalExists);
    assert_eq!(error.to_string(), "Proposal already exists");
    assert_eq!(ProgramError::from(error), ProgramError::Custom(6019));
}

#[test]
fn builders_default_to_the_canonical_event_accounts() {
    let key = Address::new_from_array([1; 32]);
    let instructions = [
        ProposeBuilder::new()
            .current_authority(key, true)
            .payer(key)
            .mint(key)
            .handshake(key)
            .token_program(key)
            .interface(0)
            .raw_type(0)
            .not_before(0)
            .expires_at(1)
            .instruction(),
        AcknowledgeBuilder::new()
            .receiver(key, true)
            .handshake(key)
            .created_slot(1)
            .instruction(),
        ExecuteBuilder::new()
            .current_authority(key, true)
            .mint(key)
            .handshake(key)
            .rent_payer(key)
            .token_program(key)
            .created_slot(1)
            .instruction(),
        CancelBuilder::new()
            .current_authority(key, true)
            .mint(key)
            .handshake(key)
            .rent_payer(key)
            .token_program(key)
            .instruction(),
        ExpireBuilder::new()
            .handshake(key)
            .rent_payer(key)
            .instruction(),
        DeclineBuilder::new()
            .receiver(key, true)
            .handshake(key)
            .rent_payer(key)
            .created_slot(1)
            .instruction(),
    ];
    for ix in instructions {
        let accounts = &ix.accounts[ix.accounts.len().checked_sub(2).unwrap()..];
        assert_eq!(accounts[0].pubkey, EVENT_AUTHORITY);
        assert_eq!(accounts[1].pubkey, ID);
        assert!(
            accounts
                .iter()
                .all(|account| !account.is_signer && !account.is_writable)
        );
    }
}
