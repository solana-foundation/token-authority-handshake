mod fixtures;

use {
    core::mem::{align_of, offset_of, size_of},
    solana_address::Address,
    solana_program_error::ProgramError,
    token_authority_handshake_interface::{
        ID, error::HandshakeError, instruction::HandshakeInstruction, pda::find_handshake_pda,
        state::Handshake,
    },
};

fn instruction_vectors() -> Vec<(HandshakeInstruction, Vec<u8>)> {
    vec![
        (
            HandshakeInstruction::Propose {
                interface: 0,
                raw_type: 255,
                receiver: None,
                not_before: -1,
                expires_at: 0x0807060504030201,
            },
            fixtures::bytes("propose_none"),
        ),
        (
            HandshakeInstruction::Propose {
                interface: 2,
                raw_type: 0,
                receiver: Some(Address::new_from_array([0x42; 32])),
                not_before: -1,
                expires_at: 0x0807060504030201,
            },
            fixtures::bytes("propose_some"),
        ),
        (
            HandshakeInstruction::Acknowledge {
                created_slot: 0x0807060504030201,
            },
            fixtures::bytes("acknowledge"),
        ),
        (
            HandshakeInstruction::Execute {
                created_slot: 0x0807060504030201,
            },
            fixtures::bytes("execute"),
        ),
        (HandshakeInstruction::Cancel, fixtures::bytes("cancel")),
        (HandshakeInstruction::Expire, fixtures::bytes("expire")),
        (
            HandshakeInstruction::Decline {
                created_slot: 0x0807060504030201,
            },
            fixtures::bytes("decline"),
        ),
    ]
}

#[test]
fn instruction_golden_bytes() {
    for (instruction, bytes) in instruction_vectors() {
        assert_eq!(wincode::serialize(&instruction).unwrap(), bytes);
        assert_eq!(HandshakeInstruction::unpack(&bytes).unwrap(), instruction);
    }
}

#[test]
fn reject_malformed_instruction_bytes() {
    for (_, mut bytes) in instruction_vectors() {
        for len in 0..bytes.len() {
            assert_eq!(
                HandshakeInstruction::unpack(&bytes[..len]),
                Err(ProgramError::InvalidInstructionData)
            );
        }
        bytes.push(0);
        assert_eq!(
            HandshakeInstruction::unpack(&bytes),
            Err(ProgramError::InvalidInstructionData)
        );
    }
    // Tags 0..=5 are defined instructions (Decline is 5); all other u8 tags are unknown.
    for tag in 6..=255 {
        assert_eq!(
            HandshakeInstruction::unpack(&[tag]),
            Err(ProgramError::InvalidInstructionData)
        );
    }
    let (_, valid) = instruction_vectors().remove(0);
    for tag in 2..=255 {
        let mut bytes = valid.clone();
        bytes[3] = tag;
        assert_eq!(
            HandshakeInstruction::unpack(&bytes),
            Err(ProgramError::InvalidInstructionData)
        );
    }
    // The old Cancel ABI carried created_slot. It must not be accepted.
    assert_eq!(
        HandshakeInstruction::unpack(&[3; 9]),
        Err(ProgramError::InvalidInstructionData)
    );
}

#[test]
fn handshake_layout_and_golden_bytes() {
    assert_eq!(size_of::<Handshake>(), 192);
    assert_eq!(align_of::<Handshake>(), 1);
    assert_eq!(
        [
            offset_of!(Handshake, discriminator),
            offset_of!(Handshake, bump),
            offset_of!(Handshake, interface),
            offset_of!(Handshake, raw_type),
            offset_of!(Handshake, mode),
            offset_of!(Handshake, acknowledged),
            offset_of!(Handshake, padding),
            offset_of!(Handshake, mint),
            offset_of!(Handshake, token_program),
            offset_of!(Handshake, proposer),
            offset_of!(Handshake, receiver),
            offset_of!(Handshake, rent_payer),
            offset_of!(Handshake, not_before),
            offset_of!(Handshake, expires_at),
            offset_of!(Handshake, created_slot),
        ],
        [0, 1, 2, 3, 4, 5, 6, 8, 40, 72, 104, 136, 168, 176, 184]
    );
    let record = Handshake {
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
        not_before: (-2i64).to_le_bytes(),
        expires_at: 0x0807060504030201i64.to_le_bytes(),
        created_slot: 0x8877665544332211u64.to_le_bytes(),
    };
    let mut golden = fixtures::bytes("handshake");
    assert_eq!(wincode::serialize(&record).unwrap(), golden);
    assert_eq!(Handshake::from_bytes(&golden).unwrap(), record);
    for len in 0..golden.len() {
        assert_eq!(
            Handshake::from_bytes(&golden[..len]),
            Err(HandshakeError::InvalidHandshakeAccount.into())
        );
    }
    golden.push(0);
    assert!(Handshake::from_bytes(&golden).is_err());
    golden.pop();
    for discriminator in [0, 2, 255] {
        golden[0] = discriminator;
        assert_eq!(
            Handshake::from_bytes(&golden),
            Err(HandshakeError::InvalidHandshakeAccount.into())
        );
    }
}

#[test]
fn pda_seed_contract() {
    // Independent frozen address retained from the full implementation.
    assert_eq!(
        find_handshake_pda(&Address::new_from_array([7; 32]), 0, 1).0,
        "7HbH1p2V3w9aJ4M7q4YRnkbwHp2vrZ4SLVAQGLf8EjKz"
            .parse::<Address>()
            .unwrap(),
    );
    let mint = Address::new_from_array([0x42; 32]);
    let (address, bump) = find_handshake_pda(&mint, 0, 255);
    assert_eq!(
        address,
        Address::create_program_address(&[b"handshake", mint.as_ref(), &[0], &[255], &[bump]], &ID)
            .unwrap()
    );
    assert_ne!(address, find_handshake_pda(&mint, 1, 0).0);
    assert_ne!(address, find_handshake_pda(&mint, 0, 0).0);
    assert_ne!(
        address,
        find_handshake_pda(&Address::new_from_array([0x43; 32]), 0, 255).0
    );
}

#[test]
fn stable_error_codes() {
    use HandshakeError::*;
    for (error, code) in [
        (InvalidInterface, 6000),
        (UnsupportedAuthorityType, 6001),
        (InvalidTokenProgram, 6002),
        (InvalidMint, 6003),
        (InvalidReceiver, 6004),
        (InvalidWindow, 6005),
        (CoolingPeriodTooShort, 6006),
        (InvalidHandshakeAccount, 6007),
        (ProposalMismatch, 6008),
        (NotTransfer, 6009),
        (AlreadyAcknowledged, 6010),
        (NotAcknowledged, 6011),
        (Expired, 6012),
        (NotExpired, 6013),
        (TooEarly, 6014),
        (ProposerMismatch, 6015),
        (RentPayerMismatch, 6016),
        (ReceiverMismatch, 6017),
        (InvalidMultisig, 6018),
        (ProposalExists, 6019),
    ] {
        assert_eq!(ProgramError::from(error), ProgramError::Custom(code));
    }
}

#[test]
fn window_constants_match_shared_contract() {
    let values = fixtures::values();
    assert_eq!(
        token_authority_handshake_interface::MAX_WINDOW,
        values["max_window"].as_i64().unwrap()
    );
    assert_eq!(
        token_authority_handshake_interface::MIN_COOLING,
        values["min_cooling"].as_i64().unwrap()
    );
}
