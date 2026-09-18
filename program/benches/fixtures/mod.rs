//! Fixed benchmark inputs, independent of the integration test harness.

use {
    mollusk_svm::{Mollusk, program, result::Check},
    mollusk_svm_programs_token::{token, token2022},
    solana_account::Account,
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
    solana_rent::Rent,
    solana_sdk_ids::system_program,
    token_authority_handshake_client::instructions::*,
    token_authority_handshake_interface::{
        ID,
        pda::{EVENT_AUTHORITY, find_handshake_pda},
        state::INTERFACE_METADATA,
    },
};

pub const NOW: i64 = 1_700_000_000;
const SLOT: u64 = 1_000;
const MINT: Address = Address::new_from_array([1; 32]);
const HOLDER: Address = Address::new_from_array([2; 32]);
const PAYER: Address = Address::new_from_array([3; 32]);
const RECEIVER: Address = Address::new_from_array([4; 32]);

pub struct Fixture {
    pub vm: Mollusk,
    pub args: ProposeInstructionArgs,
    accounts: Vec<(Address, Account)>,
    mint_program: Address,
    record: Address,
    holder_signers: Vec<AccountMeta>,
    receiver_signers: Vec<AccountMeta>,
}

impl Fixture {
    pub fn new(mint_program: Address, interface: u8) -> Self {
        let record = find_handshake_pda(&MINT, interface, 0).0;
        let mut vm = Mollusk::new(&ID, "token_authority_handshake_program");
        token::add_program(&mut vm);
        vm.add_program(&token2022::ID, "spl_token_2022-11.0.0");
        vm.sysvars.clock.unix_timestamp = NOW;
        vm.sysvars.clock.slot = SLOT;

        // Base Mint: COption<Pubkey> mint authority, initialized flag, then
        // COption<Pubkey> freeze authority. Supply and decimals are zero.
        let mut data = vec![0; 82];
        data[0] = 1;
        data[4..36].copy_from_slice(HOLDER.as_ref());
        data[45] = 1;
        data[46] = 1;
        data[50..82].copy_from_slice(HOLDER.as_ref());
        if interface != 0 {
            assert_eq!(mint_program, token2022::ID);
            // Token-2022 Mint prefix, followed by a TLV header and value.
            // TokenMetadata (19) / TokenGroup (21): authority, mint and
            // 16 zero bytes for empty metadata fields / zero group sizes.
            data.resize(166, 0);
            data[165] = 1;
            let extension: u16 = if interface == INTERFACE_METADATA {
                19
            } else {
                21
            };
            data.extend_from_slice(&extension.to_le_bytes());
            data.extend_from_slice(&80u16.to_le_bytes());
            data.extend_from_slice(HOLDER.as_ref());
            data.extend_from_slice(MINT.as_ref());
            data.extend_from_slice(&[0; 16]);
        }
        let mut mint = Account::new(
            Rent::default().minimum_balance(data.len()),
            data.len(),
            &mint_program,
        );
        mint.data = data;
        let accounts = vec![
            (MINT, mint),
            (HOLDER, wallet(1_000_000)),
            (PAYER, wallet(10_000_000_000)),
            (RECEIVER, wallet(1_000_000)),
            (record, Account::default()),
            (EVENT_AUTHORITY, Account::default()),
            (ID, program::create_program_account_loader_v3(&ID)),
            program::keyed_account_for_system_program(),
            token::keyed_account(),
            (
                token2022::ID,
                program::create_program_account_loader_v3(&token2022::ID),
            ),
        ];
        Self {
            vm,
            args: ProposeInstructionArgs {
                interface,
                raw_type: 0,
                receiver: Some(RECEIVER),
                not_before: 0,
                expires_at: NOW + 2 * 86_400,
            },
            accounts,
            mint_program,
            record,
            holder_signers: vec![],
            receiver_signers: vec![],
        }
    }

    pub fn prefund(&mut self, lamports: u64) {
        self.replace(self.record, wallet(lamports));
    }

    pub fn multisig(&mut self, threshold: u8, count: u8) {
        // Separate fixed member keys for holder and receiver. Only the required
        // threshold members are supplied, in their stored order.
        for (authority, start) in [(HOLDER, 10u8), (RECEIVER, 30u8)] {
            let members: Vec<_> = (start..start.checked_add(count).unwrap())
                .map(|byte| Address::new_from_array([byte; 32]))
                .collect();
            let mut account = Account::new(
                Rent::default().minimum_balance(355),
                355,
                &self.mint_program,
            );
            account.data[..3].copy_from_slice(&[threshold, count, 1]);
            for (key, bytes) in members.iter().zip(account.data[3..].chunks_exact_mut(32)) {
                bytes.copy_from_slice(key.as_ref());
                self.accounts.push((*key, wallet(1_000_000)));
            }
            self.replace(authority, account);
            let signers = members
                .iter()
                .take(usize::from(threshold))
                .map(|key| AccountMeta::new_readonly(*key, true))
                .collect();
            if authority == HOLDER {
                self.holder_signers = signers;
            } else {
                self.receiver_signers = signers;
            }
        }
    }

    fn replace(&mut self, address: Address, account: Account) {
        self.accounts
            .iter_mut()
            .find(|(key, _)| *key == address)
            .unwrap()
            .1 = account;
    }

    pub fn prepare(&mut self, instruction: &Instruction) {
        let result = self.vm.process_and_validate_instruction(
            instruction,
            &self.accounts,
            &[Check::success()],
        );
        self.accounts = result.resulting_accounts;
    }

    pub fn measure(&self, instruction: &Instruction) -> u64 {
        let result = self.vm.process_and_validate_instruction(
            instruction,
            &self.accounts,
            &[Check::success()],
        );
        // Do not store resulting_accounts: each measurement starts from the
        // prepared snapshot, and a failed instruction can never be a baseline.
        result.compute_units_consumed
    }

    pub fn propose(&self) -> Instruction {
        Propose {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (HOLDER, self.holder_signers.is_empty()),
            payer: PAYER,
            mint: MINT,
            handshake: self.record,
            token_program: self.mint_program,
            system_program: system_program::ID,
        }
        .instruction_with_remaining_accounts(self.args.clone(), &self.holder_signers)
    }

    pub fn acknowledge(&self) -> Instruction {
        Acknowledge {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            receiver: (RECEIVER, self.receiver_signers.is_empty()),
            handshake: self.record,
        }
        .instruction_with_remaining_accounts(
            AcknowledgeInstructionArgs { created_slot: SLOT },
            &self.receiver_signers,
        )
    }

    pub fn execute(&self) -> Instruction {
        Execute {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (HOLDER, self.holder_signers.is_empty()),
            mint: MINT,
            handshake: self.record,
            rent_payer: PAYER,
            token_program: self.mint_program,
        }
        .instruction_with_remaining_accounts(
            ExecuteInstructionArgs { created_slot: SLOT },
            &self.holder_signers,
        )
    }

    pub fn decline(&self) -> Instruction {
        Decline {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            receiver: (RECEIVER, self.receiver_signers.is_empty()),
            handshake: self.record,
            rent_payer: PAYER,
        }
        .instruction_with_remaining_accounts(
            DeclineInstructionArgs { created_slot: SLOT },
            &self.receiver_signers,
        )
    }

    pub fn cancel(&self) -> Instruction {
        Cancel {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (HOLDER, self.holder_signers.is_empty()),
            mint: MINT,
            handshake: self.record,
            rent_payer: PAYER,
            token_program: self.mint_program,
        }
        .instruction_with_remaining_accounts(&self.holder_signers)
    }

    pub fn expire(&self) -> Instruction {
        Expire {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            handshake: self.record,
            rent_payer: PAYER,
        }
        .instruction()
    }
}

fn wallet(lamports: u64) -> Account {
    Account::new(lamports, 0, &system_program::ID)
}
