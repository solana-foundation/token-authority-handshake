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
    let mut transfer = vec![0, 2, 0, 1];
    transfer.extend_from_slice(&[0x42; 32]);
    transfer.extend_from_slice(&[0xff; 8]);
    transfer.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    vec![
        (
            HandshakeInstruction::Propose {
                interface: 0,
                raw_type: 255,
                receiver: None,
                not_before: -1,
                expires_at: 0x0807060504030201,
            },
            vec![
                0, 0, 255, 0, 255, 255, 255, 255, 255, 255, 255, 255, 1, 2, 3, 4, 5, 6, 7, 8,
            ],
        ),
        (
            HandshakeInstruction::Propose {
                interface: 2,
                raw_type: 0,
                receiver: Some(Address::new_from_array([0x42; 32])),
                not_before: -1,
                expires_at: 0x0807060504030201,
            },
            transfer,
        ),
        (
            HandshakeInstruction::Acknowledge {
                created_slot: 0x0807060504030201,
            },
            vec![1, 1, 2, 3, 4, 5, 6, 7, 8],
        ),
        (
            HandshakeInstruction::Execute {
                created_slot: 0x0807060504030201,
            },
            vec![2, 1, 2, 3, 4, 5, 6, 7, 8],
        ),
        (HandshakeInstruction::Cancel, vec![3]),
        (HandshakeInstruction::Expire, vec![4]),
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
    for tag in 5..=255 {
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
    let mut golden = vec![1, 254, 0, 255, 0, 1, 0, 0];
    for value in [0x11, 0x22, 0x33, 0x44, 0x55] {
        golden.extend_from_slice(&[value; 32]);
    }
    golden.extend_from_slice(&[254, 255, 255, 255, 255, 255, 255, 255]);
    golden.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    golden.extend_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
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
        (InvalidInterface, 0),
        (UnsupportedAuthorityType, 1),
        (InvalidTokenProgram, 2),
        (InvalidMint, 3),
        (InvalidReceiver, 4),
        (InvalidWindow, 5),
        (CoolingPeriodTooShort, 6),
        (InvalidHandshakeAccount, 7),
        (ProposalMismatch, 8),
        (NotTransfer, 9),
        (AlreadyAcknowledged, 10),
        (NotAcknowledged, 11),
        (Expired, 12),
        (NotExpired, 13),
        (TooEarly, 14),
        (ProposerMismatch, 15),
        (RentPayerMismatch, 16),
        (ReceiverMismatch, 17),
        (InvalidMultisig, 18),
    ] {
        assert_eq!(ProgramError::from(error), ProgramError::Custom(code));
    }
}
