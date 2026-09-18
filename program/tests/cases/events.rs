use {
    crate::helpers::*,
    mollusk_svm::result::InstructionResult,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_program_error::ProgramError,
    token_authority_handshake_interface::{
        ID, MIN_COOLING,
        events::*,
        pda::EVENT_AUTHORITY,
        state::{INTERFACE_SET_AUTHORITY, MODE_RENOUNCE, MODE_TRANSFER},
    },
};

pub(super) fn emitted(result: &InstructionResult) -> HandshakeEvent {
    let keys = result.message.as_ref().unwrap().account_keys();
    let events: Vec<_> = result
        .inner_instructions
        .iter()
        .filter(|inner| {
            keys[usize::from(inner.instruction.program_id_index)] == ID
                && inner.instruction.data.starts_with(&EVENT_CPI_PREFIX)
        })
        .collect();
    assert_eq!(events.len(), 1);
    let event = &events[0].instruction;
    assert_eq!(event.accounts.len(), 1);
    assert_eq!(keys[usize::from(event.accounts[0])], EVENT_AUTHORITY);
    assert_eq!(
        result.inner_instructions.last().unwrap().instruction,
        *event
    );
    for inner in &result.inner_instructions {
        if keys[usize::from(inner.instruction.program_id_index)] == TOKEN {
            assert!(
                !inner
                    .instruction
                    .accounts
                    .iter()
                    .any(|index| keys[usize::from(*index)] == EVENT_AUTHORITY)
            );
        }
    }
    HandshakeEvent::unpack(&ID, &event.data).unwrap()
}

#[test]
fn successful_instructions_emit_verified_fields_after_mutation_and_closure() {
    for close in ["execute", "cancel", "expire", "decline"] {
        let mut s = Scenario::new(TOKEN);
        let context = EventContext {
            handshake: s.record,
            created_slot: SLOT,
            mint: s.mint,
            interface: INTERFACE_SET_AUTHORITY,
            raw_type: 0,
        };
        let proposed = s.run(&s.propose_ix(), Ok(()));
        assert_eq!(
            emitted(&proposed),
            HandshakeEvent::Proposed(Proposed {
                context,
                token_program: TOKEN,
                proposer: s.holder,
                receiver: s.receiver,
                rent_payer: s.payer,
                mode: MODE_TRANSFER,
                not_before: 0,
                expires_at: NOW + DAY,
            })
        );
        let acknowledged = s.run(&s.acknowledge_ix(), Ok(()));
        assert_eq!(s.state().acknowledged, 1);
        assert_eq!(
            emitted(&acknowledged),
            HandshakeEvent::Acknowledged(Acknowledged {
                context,
                receiver: s.receiver
            })
        );
        let (ix, expected) = match close {
            "execute" => (
                s.execute_ix(),
                HandshakeEvent::Executed(Executed {
                    context,
                    previous_authority: s.holder,
                    receiver: s.receiver,
                    mode: MODE_TRANSFER,
                    rent_payer: s.payer,
                }),
            ),
            "cancel" => (
                s.cancel_ix(),
                HandshakeEvent::Cancelled(Cancelled {
                    context,
                    cancelled_by: s.holder,
                    rent_payer: s.payer,
                }),
            ),
            "expire" => {
                s.time(NOW + DAY + 1);
                (
                    s.expire_ix(),
                    HandshakeEvent::Expired(Expired {
                        context,
                        rent_payer: s.payer,
                    }),
                )
            }
            "decline" => (
                s.decline_ix(),
                HandshakeEvent::Declined(Declined {
                    context,
                    receiver: s.receiver,
                    rent_payer: s.payer,
                }),
            ),
            _ => unreachable!(),
        };
        let result = s.run(&ix, Ok(()));
        assert_eq!(emitted(&result), expected);
        assert!(s.account(s.record).data.is_empty());
    }
}

#[test]
fn renounce_events_encode_no_receiver() {
    let mut s = Scenario::new(TOKEN);
    s.args.receiver = None;
    s.args.not_before = NOW + MIN_COOLING;
    s.args.expires_at = NOW + 2 * DAY;
    let HandshakeEvent::Proposed(event) = emitted(&s.run(&s.propose_ix(), Ok(()))) else {
        panic!("expected Proposed")
    };
    assert_eq!(event.mode, MODE_RENOUNCE);
    assert_eq!(event.receiver, Address::default());
    s.time(NOW + MIN_COOLING);
    let HandshakeEvent::Executed(event) = emitted(&s.run(&s.execute_ix(), Ok(()))) else {
        panic!("expected Executed")
    };
    assert_eq!(event.mode, MODE_RENOUNCE);
    assert_eq!(event.receiver, Address::default());
}

#[test]
fn invalid_event_accounts_roll_back_each_business_action() {
    for instruction in [
        "propose",
        "acknowledge",
        "execute",
        "cancel",
        "expire",
        "decline",
    ] {
        for wrong_program in [false, true] {
            let mut s = Scenario::new(TOKEN);
            if instruction != "propose" {
                s.propose();
            }
            if instruction == "execute" {
                s.acknowledge();
            }
            if instruction == "expire" {
                s.time(NOW + DAY + 1);
            }
            let mut ix = match instruction {
                "propose" => s.propose_ix(),
                "acknowledge" => s.acknowledge_ix(),
                "execute" => s.execute_ix(),
                "cancel" => s.cancel_ix(),
                "expire" => s.expire_ix(),
                "decline" => s.decline_ix(),
                _ => unreachable!(),
            };
            let target = if wrong_program { ID } else { EVENT_AUTHORITY };
            ix.accounts
                .iter_mut()
                .find(|account| account.pubkey == target)
                .unwrap()
                .pubkey = if wrong_program { TOKEN } else { s.receiver };
            // Scenario::run verifies every account, including creation and close/refund rollback.
            s.run(
                &ix,
                Err(if wrong_program {
                    ProgramError::IncorrectProgramId
                } else {
                    ProgramError::InvalidSeeds
                }),
            );
        }
    }
}

#[test]
fn partial_event_prefixes_are_not_routed_as_events() {
    let s = Scenario::new(TOKEN);
    for length in 1..EVENT_CPI_PREFIX.len() {
        s.run(
            &Instruction::new_with_bytes(ID, &EVENT_CPI_PREFIX[..length], vec![]),
            Err(ProgramError::InvalidInstructionData),
        );
    }
    for index in 0..EVENT_CPI_PREFIX.len() {
        let mut data = EVENT_CPI_PREFIX.to_vec();
        data[index] ^= 1;
        s.run(
            &Instruction::new_with_bytes(ID, &data, vec![]),
            Err(ProgramError::InvalidInstructionData),
        );
    }
}

#[test]
fn internal_handler_authenticates_accounts_and_envelope() {
    let s = Scenario::new(TOKEN);
    let mut data = EVENT_CPI_PREFIX.to_vec();
    data.extend_from_slice(&[0; EVENT_DISCRIMINATOR_LEN]);
    let ix = |accounts| Instruction::new_with_bytes(ID, &data, accounts);
    s.run(&ix(vec![]), Err(ProgramError::NotEnoughAccountKeys));
    s.run(
        &ix(vec![AccountMeta::new_readonly(s.holder, true)]),
        Err(ProgramError::InvalidSeeds),
    );
    s.run(
        &ix(vec![AccountMeta::new_readonly(EVENT_AUTHORITY, false)]),
        Err(ProgramError::MissingRequiredSignature),
    );
    s.run(
        &ix(vec![
            AccountMeta::new_readonly(EVENT_AUTHORITY, false),
            AccountMeta::new_readonly(s.holder, true),
        ]),
        Err(ProgramError::InvalidArgument),
    );
    // Inject signer privilege in the instruction harness solely to isolate envelope validation.
    // A real transaction cannot produce an outer signature for this PDA.
    for invalid in [data[..EVENT_HEADER_LEN - 1].to_vec(), {
        let mut bytes = data.clone();
        bytes[EVENT_CPI_PREFIX.len() - 1] ^= 1;
        bytes
    }] {
        s.run(
            &Instruction::new_with_bytes(
                ID,
                &invalid,
                vec![AccountMeta::new_readonly(EVENT_AUTHORITY, true)],
            ),
            Err(ProgramError::InvalidInstructionData),
        );
    }
}

#[test]
fn writable_event_accounts_are_accepted() {
    let s = Scenario::new(TOKEN);
    let mut ix = s.propose_ix();
    for account in &mut ix.accounts {
        if account.pubkey == EVENT_AUTHORITY || account.pubkey == ID {
            account.is_writable = true;
        }
    }
    emitted(&s.run(&ix, Ok(())));
}

#[test]
fn deployment_under_another_program_id_is_rejected() {
    let mut s = Scenario::new(TOKEN);
    let wrong_id = Address::new_unique();
    s.ctx
        .mollusk
        .add_program(&wrong_id, "token_authority_handshake_program");
    let mut ix = s.propose_ix();
    ix.program_id = wrong_id;
    s.run(&ix, Err(ProgramError::IncorrectProgramId));
}

#[test]
fn event_depth_boundary_rolls_back_acknowledge() {
    let mut s = Scenario::new(TOKEN);
    s.propose();
    s.ctx.mollusk.compute_budget.max_instruction_stack_depth = 1;
    s.assert_rejected(&s.acknowledge_ix());
    assert_eq!(s.state().acknowledged, 0);
    s.ctx.mollusk.compute_budget.max_instruction_stack_depth = 2;
    emitted(&s.run(&s.acknowledge_ix(), Ok(())));
}

#[test]
fn nested_event_depth_and_failed_callee_cannot_be_ignored() {
    let mut s = Scenario::new(TOKEN);
    let caller = Address::new_from_array([9; 32]);
    s.ctx.mollusk.add_program(&caller, "handshake_test_caller");
    s.propose();
    let wrap = |ix: Instruction, ignore_failure: bool| {
        let mut accounts = vec![
            AccountMeta::new_readonly(ID, false),
            AccountMeta::new_readonly(s.receiver, true),
        ];
        accounts.extend(ix.accounts);
        // No PDA signature needed; bit 1 asks the fixture to ignore the CPI Result.
        let mut data = vec![if ignore_failure { 2 } else { 0 }, 0];
        data.extend(ix.data);
        Instruction::new_with_bytes(caller, &data, accounts)
    };
    let mut bad = s.acknowledge_ix();
    bad.accounts
        .iter_mut()
        .find(|account| account.pubkey == EVENT_AUTHORITY)
        .unwrap()
        .pubkey = s.holder;
    s.run(&wrap(bad, true), Err(ProgramError::InvalidSeeds));
    assert_eq!(s.state().acknowledged, 0);

    let nested = wrap(s.acknowledge_ix(), false);
    s.ctx.mollusk.compute_budget.max_instruction_stack_depth = 2;
    s.assert_rejected(&nested);
    assert_eq!(s.state().acknowledged, 0);
    s.ctx.mollusk.compute_budget.max_instruction_stack_depth = 3;
    emitted(&s.run(&nested, Ok(())));
}
