use {
    crate::helpers::*,
    bolero::TypeGenerator,
    mollusk_svm::result::ProgramResult,
    solana_program_error::ProgramError,
    solana_rent::Rent,
    token_authority_handshake_interface::{
        ID, MIN_COOLING,
        error::HandshakeError as Error,
        pda::find_handshake_pda,
        state::{Handshake, MODE_RENOUNCE, MODE_TRANSFER},
    },
};

#[derive(Clone, Copy, Debug, TypeGenerator)]
enum Action {
    Propose,
    Acknowledge,
    Execute,
    Cancel,
    Decline,
    Expire,
    Advance(u8),
}

#[derive(Clone, Copy, Debug, TypeGenerator)]
struct Step {
    action: Action,
    stale: bool,
    unsigned: bool,
}

#[test_case::test_matrix([MODE_TRANSFER, MODE_RENOUNCE])]
fn handshake_sequence_fuzz(mode: u8) {
    use Action::*;
    for token in [TOKEN, TOKEN_2022] {
        let mut s = std::panic::AssertUnwindSafe(Scenario::new(token));
        let initial = s.ctx.account_store.borrow().clone();
        let (holder, receiver) = (s.holder, s.receiver);
        let mut run = |steps: &[Step]| {
            *s.ctx.account_store.borrow_mut() = initial.clone();
            s.holder = holder;
            s.receiver = receiver;
            run_trace(&mut s, steps, mode);
        };
        // Mandatory histories also exercise each single stale-slot/missing-signature
        // perturbation. Random traces extend these; they do not replace them.
        let histories: &[&[Action]] = &[
            &[Propose, Execute, Advance(2), Execute, Propose],
            &[
                Propose,
                Acknowledge,
                Advance(1),
                Execute,
                Advance(1),
                Execute,
            ],
            &[Propose, Acknowledge, Advance(4), Expire, Execute, Decline],
            &[Propose, Acknowledge, Advance(5), Execute, Expire, Expire],
            &[Propose, Decline, Propose, Acknowledge, Cancel],
            &[Propose, Cancel, Propose, Acknowledge, Advance(2), Execute],
            &[Propose, Acknowledge, Advance(2), Execute, Propose, Decline],
        ];
        for history in histories {
            let steps: Vec<_> = history
                .iter()
                .map(|&action| Step {
                    action,
                    stale: false,
                    unsigned: false,
                })
                .collect();
            run(&steps);
            for index in 0..steps.len() {
                for unsigned in [false, true] {
                    let mut altered = steps.clone();
                    altered[index].stale = !unsigned;
                    altered[index].unsigned = unsigned;
                    run(&altered);
                }
            }
        }
        bolero::check!()
            .with_generator(bolero::produce::<Vec<Step>>().with().len(1usize..=12))
            .with_iterations(128)
            .for_each(|steps| run(steps));
    }
}

fn run_trace(s: &mut Scenario, steps: &[Step], mode: u8) {
    use Action::*;
    let mut record: Option<Handshake> = None;
    let mut mint = s.account(s.mint);
    let payer_balance = s.account(s.payer).lamports;
    let rent = Rent::default().minimum_balance(Handshake::LEN);
    let mut old_slot = SLOT;
    let transfer = mode == MODE_TRANSFER;
    let mut renounced = false;
    // Two ticks reach the execution boundary in either mode.
    let tick = if transfer { 1 } else { MIN_COOLING / 2 };
    s.time(NOW);
    s.ctx.mollusk.sysvars.clock.slot = SLOT;
    for (index, step) in steps.iter().enumerate() {
        // Separate slots deliberately exclude the contract's same-slot reuse case.
        let clock = &mut s.ctx.mollusk.sysvars.clock;
        clock.slot = clock.slot.checked_add(1).unwrap();
        let now = clock.unix_timestamp;
        if let Advance(delta) = step.action {
            let elapsed = i64::from(delta % 6).checked_mul(tick).unwrap();
            s.time(now.checked_add(elapsed).unwrap());
            continue;
        }
        let live = record.is_some();
        let expired = record.is_some_and(|r| now > i64::from_le_bytes(r.expires_at));
        let early = record.is_some_and(|r| now < i64::from_le_bytes(r.not_before));
        let acknowledged = record.is_some_and(|r| r.acknowledged == 1);
        let slot_bound = matches!(step.action, Acknowledge | Execute | Decline);
        // Every guard the model knows to be violated. Which of several fires
        // first is an implementation detail; a lone violation pins the error.
        let violations: Vec<ProgramError> = match step.action {
            Propose => vec![
                (live, Error::ProposalExists.into()),
                (
                    renounced,
                    spl_token_interface::error::TokenError::FixedSupply.into(),
                ),
            ],
            _ if !live => vec![(true, ProgramError::IllegalOwner)],
            Acknowledge => vec![
                (!transfer, Error::NotTransfer.into()),
                (acknowledged, Error::AlreadyAcknowledged.into()),
                (expired, Error::Expired.into()),
            ],
            Execute => vec![
                (transfer && !acknowledged, Error::NotAcknowledged.into()),
                (early, Error::TooEarly.into()),
                (expired, Error::Expired.into()),
            ],
            Expire => vec![(!expired, Error::NotExpired.into())],
            Decline => vec![(!transfer, Error::NotTransfer.into())],
            Cancel => vec![],
            Advance(_) => unreachable!(),
        }
        .into_iter()
        .chain([
            (
                live && slot_bound && step.stale,
                Error::ProposalMismatch.into(),
            ),
            (
                step.unsigned && !matches!(step.action, Expire),
                ProgramError::MissingRequiredSignature,
            ),
        ])
        .filter_map(|(violated, error)| violated.then_some(error))
        .collect();
        let expected = violations.is_empty();
        let mut ix = match step.action {
            Propose => {
                s.args.receiver = transfer.then_some(s.receiver);
                s.args.not_before = now.checked_add(tick.checked_mul(2).unwrap()).unwrap();
                s.args.expires_at = now.checked_add(tick.checked_mul(4).unwrap()).unwrap();
                s.propose_ix()
            }
            Acknowledge => s.acknowledge_ix(),
            Execute => s.execute_ix(),
            Cancel => s.cancel_ix(),
            Decline => s.decline_ix(),
            Expire => s.expire_ix(),
            Advance(_) => unreachable!(),
        };
        if slot_bound {
            let slot = if step.stale {
                old_slot
            } else {
                record.map_or(SLOT, |r| u64::from_le_bytes(r.created_slot))
            };
            ix.data[1..].copy_from_slice(&slot.to_le_bytes());
        }
        if step.unsigned && !matches!(step.action, Expire) {
            ix.accounts[0].is_signer = false;
        }
        let before = s.ctx.account_store.borrow().clone();
        let result = s.ctx.process_instruction(&ix);
        assert!(
            match &result.program_result {
                ProgramResult::Success => expected,
                ProgramResult::Failure(error) => violations.contains(error),
                ProgramResult::UnknownError(_) => false,
            },
            "step {index}: {steps:?}; {:?}, expected one of {violations:?}",
            result.program_result
        );
        if !expected {
            for (address, account) in before {
                assert_eq!(s.account(address), account, "rollback at step {index}");
            }
        } else {
            match step.action {
                Propose => {
                    record = Some(Handshake {
                        discriminator: Handshake::DISCRIMINATOR,
                        bump: find_handshake_pda(&s.mint, 0, 0).1,
                        interface: 0,
                        raw_type: 0,
                        mode,
                        acknowledged: 0,
                        padding: [0; 2],
                        mint: s.mint,
                        token_program: s.mint_program,
                        proposer: s.holder,
                        receiver: s.args.receiver.unwrap_or_default(),
                        rent_payer: s.payer,
                        not_before: s.args.not_before.to_le_bytes(),
                        expires_at: s.args.expires_at.to_le_bytes(),
                        created_slot: s.ctx.mollusk.sysvars.clock.slot.to_le_bytes(),
                    })
                }
                Acknowledge => record.as_mut().unwrap().acknowledged = 1,
                Execute | Cancel | Decline | Expire => {
                    old_slot = u64::from_le_bytes(record.take().unwrap().created_slot);
                    if matches!(step.action, Execute) {
                        if transfer {
                            mint.data[4..36].copy_from_slice(s.receiver.as_ref());
                            std::mem::swap(&mut s.holder, &mut s.receiver);
                        } else {
                            mint.data[..36].fill(0);
                            renounced = true;
                        }
                    }
                }
                Advance(_) => unreachable!(),
            }
        }
        let mut actual_mint = s.account(s.mint);
        if renounced {
            // COption::None fixes the tag, not the unused pubkey bytes.
            actual_mint.data[4..36].fill(0);
        }
        assert_eq!(actual_mint, mint, "mint at step {index}");
        if let Some(expected) = record {
            assert_eq!(s.state(), expected, "record at step {index}");
            assert_eq!(s.account(s.record).owner, ID);
            assert_eq!(s.account(s.record).lamports, rent);
            assert_eq!(
                s.account(s.payer).lamports,
                payer_balance.checked_sub(rent).unwrap()
            );
        } else {
            s.assert_closed(payer_balance);
        }
    }
}
