use {
    sha2::{Digest, Sha256},
    solana_address::Address,
    solana_program_error::ProgramError,
    token_authority_handshake_interface::{ID, events::*, pda::*},
};

fn key(byte: u8) -> Address {
    Address::new_from_array([byte; 32])
}

#[test]
fn event_authority_constants_match_this_deployment() {
    assert_eq!(
        Address::find_program_address(&[EVENT_AUTHORITY_SEED], &ID),
        (EVENT_AUTHORITY, EVENT_AUTHORITY_BUMP),
    );
}

#[test]
fn events_match_golden_bytes_and_independent_borsh_encoding() {
    let context = EventContext {
        handshake: key(0x11),
        created_slot: 0x8877665544332211,
        mint: key(0x22),
        interface: 2,
        raw_type: 0,
    };
    // Borsh tuples express the wire order independently of wincode's derives.
    let context_bytes =
        borsh::to_vec(&([0x11u8; 32], 0x8877665544332211u64, [0x22u8; 32], 2u8, 0u8)).unwrap();
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/events.json")).unwrap();
    let cases = [
        (
            "Proposed",
            HandshakeEvent::Proposed(Proposed {
                context,
                token_program: key(0x33),
                proposer: key(0x44),
                receiver: key(0x55),
                rent_payer: key(0x66),
                mode: 0,
                not_before: -2,
                expires_at: 0x0807060504030201,
            }),
            borsh::to_vec(&(
                [0x33u8; 32],
                [0x44u8; 32],
                [0x55u8; 32],
                [0x66u8; 32],
                0u8,
                -2i64,
                0x0807060504030201i64,
            ))
            .unwrap(),
            Proposed::LEN,
        ),
        (
            "Acknowledged",
            HandshakeEvent::Acknowledged(Acknowledged {
                context,
                receiver: key(0x55),
            }),
            borsh::to_vec(&([0x55u8; 32],)).unwrap(),
            Acknowledged::LEN,
        ),
        (
            "Executed",
            HandshakeEvent::Executed(Executed {
                context,
                previous_authority: key(0x44),
                receiver: key(0x55),
                mode: 0,
                rent_payer: key(0x66),
            }),
            borsh::to_vec(&([0x44u8; 32], [0x55u8; 32], 0u8, [0x66u8; 32])).unwrap(),
            Executed::LEN,
        ),
        (
            "Cancelled",
            HandshakeEvent::Cancelled(Cancelled {
                context,
                cancelled_by: key(0x77),
                rent_payer: key(0x66),
            }),
            borsh::to_vec(&([0x77u8; 32], [0x66u8; 32])).unwrap(),
            Cancelled::LEN,
        ),
        (
            "Expired",
            HandshakeEvent::Expired(Expired {
                context,
                rent_payer: key(0x66),
            }),
            borsh::to_vec(&([0x66u8; 32],)).unwrap(),
            Expired::LEN,
        ),
        (
            "Declined",
            HandshakeEvent::Declined(Declined {
                context,
                receiver: key(0x55),
                rent_payer: key(0x66),
            }),
            borsh::to_vec(&([0x55u8; 32], [0x66u8; 32])).unwrap(),
            Declined::LEN,
        ),
    ];
    // Keep wire offsets literal here so these vectors independently pin the 8 + 8 byte header.
    for (name, event, fields, expected_length) in cases {
        let mut expected = EVENT_CPI_PREFIX.to_vec();
        expected.extend_from_slice(&Sha256::digest(format!("event:{name}"))[..8]);
        expected.extend_from_slice(&context_bytes);
        expected.extend(fields);
        let golden = fixtures[name].as_str().unwrap();
        let hex: String = expected.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex, golden, "{name}");
        let mut buffer = [0; EVENT_BUFFER_LEN];
        let length = event.pack(&mut buffer).unwrap();
        assert_eq!(length, expected_length);
        assert_eq!(&buffer[..length], expected);
        assert_eq!(HandshakeEvent::unpack(&ID, &expected), Ok(event));
        assert!(event.pack(&mut buffer[..length - 1]).is_err());
        assert_eq!(
            HandshakeEvent::unpack(&key(0x99), &expected),
            Err(ProgramError::IncorrectProgramId)
        );
        let mut bad_prefix = expected.clone();
        bad_prefix[7] ^= 1;
        let mut unknown = expected.clone();
        unknown[8..16].fill(0);
        let mut trailing = expected.clone();
        trailing.push(0);
        for invalid in [
            bad_prefix,
            unknown,
            expected[..15].to_vec(),
            expected[..length - 1].to_vec(),
            trailing,
        ] {
            assert_eq!(
                HandshakeEvent::unpack(&ID, &invalid),
                Err(ProgramError::InvalidInstructionData)
            );
        }
    }
}
