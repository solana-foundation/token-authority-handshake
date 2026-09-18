use {
    crate::helpers::*,
    bolero::TypeGenerator,
    solana_rent::Rent,
    token_authority_handshake_interface::{
        ID,
        pda::find_handshake_pda,
        state::{Handshake, MODE_TRANSFER},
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

#[test]
fn handshake_sequence_fuzz() {
    use Action::*;
    for token in [TOKEN, TOKEN_2022] {
        let mut s = std::panic::AssertUnwindSafe(Scenario::new(token));
        let initial = s.ctx.account_store.borrow().clone();
        let (holder, receiver) = (s.holder, s.receiver);
        let mut run = |steps: &[Step]| {
            *s.ctx.account_store.borrow_mut() = initial.clone();
            s.holder = holder;
            s.receiver = receiver;
            run_trace(&mut s, steps);
        };
        // Mandatory histories also exercise each single stale-slot/missing-signature
        // perturbation. Random traces extend these; they do not replace them.
        let histories: &[&[Action]] = &[
            &[Propose, Advance(2), Execute],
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

fn run_trace(s: &mut Scenario, steps: &[Step]) {
    use Action::*;
    let mut record: Option<Handshake> = None;
    let mut mint = s.account(s.mint);
    let payer_balance = s.account(s.payer).lamports;
    let rent = Rent::default().minimum_balance(Handshake::LEN);
    let mut old_slot = SLOT;
    s.time(NOW);
    s.ctx.mollusk.sysvars.clock.slot = SLOT;
    for (index, step) in steps.iter().enumerate() {
        // Separate slots deliberately exclude the contract's same-slot reuse case.
        let clock = &mut s.ctx.mollusk.sysvars.clock;
        clock.slot = clock.slot.checked_add(1).unwrap();
        let now = clock.unix_timestamp;
        if let Advance(delta) = step.action {
            s.time(now.checked_add(i64::from(delta % 6)).unwrap());
            continue;
        }
        let timely = record.is_some_and(|r| now <= i64::from_le_bytes(r.expires_at));
        let acknowledged = record.is_some_and(|r| r.acknowledged == 1);
        let ready = record.is_some_and(|r| now >= i64::from_le_bytes(r.not_before));
        let expected = match step.action {
            Propose => record.is_none(),
            Acknowledge => record.is_some() && !acknowledged && timely,
            Execute => acknowledged && timely && ready,
            Cancel | Decline => record.is_some(),
            Expire => record.is_some() && !timely,
            Advance(_) => unreachable!(),
        } && (!step.unsigned || matches!(step.action, Expire))
            && (!step.stale || !matches!(step.action, Acknowledge | Execute | Decline));
        let mut ix = match step.action {
            Propose => {
                s.args.receiver = Some(s.receiver);
                s.args.not_before = now.checked_add(2).unwrap();
                s.args.expires_at = now.checked_add(4).unwrap();
                s.propose_ix()
            }
            Acknowledge => s.acknowledge_ix(),
            Execute => s.execute_ix(),
            Cancel => s.cancel_ix(),
            Decline => s.decline_ix(),
            Expire => s.expire_ix(),
            Advance(_) => unreachable!(),
        };
        if matches!(step.action, Acknowledge | Execute | Decline) {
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
        assert_eq!(
            result.program_result.is_ok(),
            expected,
            "step {index}: {steps:?}; {:?}",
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
                        mode: MODE_TRANSFER,
                        acknowledged: 0,
                        padding: [0; 2],
                        mint: s.mint,
                        token_program: s.mint_program,
                        proposer: s.holder,
                        receiver: s.receiver,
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
                        mint.data[4..36].copy_from_slice(s.receiver.as_ref());
                        std::mem::swap(&mut s.holder, &mut s.receiver);
                    }
                }
                Advance(_) => unreachable!(),
            }
        }
        assert_eq!(s.account(s.mint), mint, "mint at step {index}");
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
