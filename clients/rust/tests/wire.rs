#[path = "../../../interface/tests/fixtures/mod.rs"]
mod fixtures;

use {
    solana_address::Address,
    token_authority_handshake_client::{
        MAX_WINDOW, MIN_COOLING, accounts::Handshake, instructions::*,
    },
};

#[test]
fn instruction_builders_match_interface_golden_bytes() {
    // Account addresses are placeholders: this test checks instruction data only.
    let account = Address::new_from_array([1; 32]);
    let created_slot = 0x0807060504030201;
    let propose = Propose {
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
                receiver: (account, true),
                handshake: account,
            }
            .instruction(AcknowledgeInstructionArgs { created_slot }),
        ),
        (
            "execute",
            Execute {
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
                handshake: account,
                rent_payer: account,
            }
            .instruction(),
        ),
        (
            "decline",
            Decline {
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
fn window_constants_match_shared_contract() {
    let values = fixtures::values();
    assert_eq!(MAX_WINDOW, values["max_window"].as_i64().unwrap());
    assert_eq!(MIN_COOLING, values["min_cooling"].as_i64().unwrap());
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
