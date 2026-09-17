use {
    mollusk_svm::{
        Mollusk, MolluskContext,
        result::{Check, InstructionResult},
    },
    mollusk_svm_programs_token::{token, token2022},
    solana_account::Account,
    solana_address::Address,
    solana_instruction::Instruction,
    solana_program_error::ProgramError,
    solana_rent::Rent,
    solana_sdk_ids::system_program,
    std::collections::HashMap,
    token_authority_handshake_client::instructions::*,
    token_authority_handshake_interface::{
        ID,
        pda::{EVENT_AUTHORITY, find_handshake_pda},
        state::Handshake,
    },
};

pub const TOKEN: Address = token::ID;
pub const TOKEN_2022: Address = token2022::ID;
pub const NOW: i64 = 1_700_000_000;
pub const SLOT: u64 = 1_000;
pub const DAY: i64 = 86_400;

pub fn wallet(lamports: u64) -> Account {
    Account::new(lamports, 0, &system_program::ID)
}

pub fn mint(mint_program: Address, holder: Address) -> Account {
    let mut account = Account::new(Rent::default().minimum_balance(82), 82, &mint_program);
    account.data[0] = 1;
    account.data[4..36].copy_from_slice(holder.as_ref());
    account.data[45] = 1;
    account.data[46] = 1;
    account.data[50..82].copy_from_slice(holder.as_ref());
    account
}

pub fn multisig(multisig_owner: Address, threshold: u8, members: &[Address]) -> Account {
    let mut account = Account::new(Rent::default().minimum_balance(355), 355, &multisig_owner);
    account.data[..3].copy_from_slice(&[threshold, members.len().try_into().unwrap(), 1]);
    for (key, bytes) in members.iter().zip(account.data[3..].chunks_exact_mut(32)) {
        bytes.copy_from_slice(key.as_ref());
    }
    account
}

pub struct Scenario {
    pub ctx: MolluskContext<HashMap<Address, Account>>,
    pub mint_program: Address,
    pub mint: Address,
    pub holder: Address,
    pub payer: Address,
    pub receiver: Address,
    pub record: Address,
    pub args: ProposeInstructionArgs,
}

impl Scenario {
    pub fn new(mint_program: Address) -> Self {
        let mint_address = Address::new_unique();
        let holder = Address::new_unique();
        let payer = Address::new_unique();
        let receiver = Address::new_unique();
        let record = find_handshake_pda(&mint_address, 0, 0).0;
        let mut vm = Mollusk::new(&ID, "token_authority_handshake_program");
        token::add_program(&mut vm);
        vm.add_program(&TOKEN_2022, "spl_token_2022-11.0.0");
        vm.sysvars.clock.unix_timestamp = NOW;
        vm.sysvars.clock.slot = SLOT;
        Self {
            ctx: vm.with_context(HashMap::from([
                (mint_address, mint(mint_program, holder)),
                (payer, wallet(10_000_000_000)),
                (holder, wallet(1_000_000)),
                (receiver, wallet(1_000_000)),
                (record, Account::default()),
            ])),
            mint_program,
            mint: mint_address,
            holder,
            payer,
            receiver,
            record,
            args: ProposeInstructionArgs {
                interface: 0,
                raw_type: 0,
                receiver: Some(receiver),
                not_before: 0,
                expires_at: NOW + DAY,
            },
        }
    }

    pub fn account(&self, address: Address) -> Account {
        self.ctx
            .account_store
            .borrow()
            .get(&address)
            .cloned()
            .unwrap_or_default()
    }

    pub fn store(&self, address: Address, account: Account) {
        self.ctx.account_store.borrow_mut().insert(address, account);
    }

    pub fn state(&self) -> Handshake {
        Handshake::from_bytes(&self.account(self.record).data).unwrap()
    }

    pub fn time(&mut self, now: i64) {
        self.ctx.mollusk.sysvars.clock.unix_timestamp = now;
    }

    pub fn run(&self, ix: &Instruction, expected: Result<(), ProgramError>) -> InstructionResult {
        let before = self.ctx.account_store.borrow().clone();
        let check = match expected {
            Ok(()) => Check::success(),
            Err(error) => Check::err(error),
        };
        let result = self.ctx.process_and_validate_instruction(ix, &[check]);
        if result.program_result.is_err() {
            self.assert_unchanged(&before);
        }
        result
    }

    /// Checks runtime/CPI failures whose exact error is not part of our ABI.
    pub fn assert_rejected(&self, ix: &Instruction) {
        let before = self.ctx.account_store.borrow().clone();
        let result = self.ctx.process_instruction(ix);
        assert!(
            result.program_result.is_err(),
            "expected instruction failure"
        );
        self.assert_unchanged(&before);
    }

    fn assert_unchanged(&self, before: &HashMap<Address, Account>) {
        // Include payer funding and the record created before a failed holder CPI.
        for (address, account) in before {
            assert_eq!(
                &self.account(*address),
                account,
                "changed account {address}"
            );
        }
    }

    pub fn propose_ix(&self) -> Instruction {
        Propose {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (self.holder, true),
            payer: self.payer,
            mint: self.mint,
            handshake: self.record,
            token_program: self.mint_program,
            system_program: system_program::ID,
        }
        .instruction(self.args.clone())
    }

    pub fn acknowledge_ix(&self) -> Instruction {
        Acknowledge {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            receiver: (self.receiver, true),
            handshake: self.record,
        }
        .instruction(AcknowledgeInstructionArgs { created_slot: SLOT })
    }

    pub fn execute_ix(&self) -> Instruction {
        Execute {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (self.holder, true),
            mint: self.mint,
            handshake: self.record,
            rent_payer: self.payer,
            token_program: self.mint_program,
        }
        .instruction(ExecuteInstructionArgs { created_slot: SLOT })
    }

    pub fn decline_ix(&self) -> Instruction {
        Decline {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            receiver: (self.receiver, true),
            handshake: self.record,
            rent_payer: self.payer,
        }
        .instruction(DeclineInstructionArgs { created_slot: SLOT })
    }

    pub fn cancel_ix(&self) -> Instruction {
        Cancel {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            current_authority: (self.holder, true),
            mint: self.mint,
            handshake: self.record,
            rent_payer: self.payer,
            token_program: self.mint_program,
        }
        .instruction()
    }

    pub fn expire_ix(&self) -> Instruction {
        Expire {
            event_authority: EVENT_AUTHORITY,
            self_program: ID,
            handshake: self.record,
            rent_payer: self.payer,
        }
        .instruction()
    }

    pub fn propose(&self) {
        self.run(&self.propose_ix(), Ok(()));
    }

    pub fn acknowledge(&self) {
        self.run(&self.acknowledge_ix(), Ok(()));
    }

    pub fn assert_closed(&self, refund: u64) {
        assert_eq!(self.account(self.record).lamports, 0);
        assert!(self.account(self.record).data.is_empty());
        assert_eq!(self.account(self.payer).lamports, refund);
    }
}

// Token-2022 TLV layout: base Mint, padding to offset 165, account type,
// then u16 extension type, u16 length, and the extension value.
pub fn extension_mint(s: &Scenario, extension: u16, value: &[u8]) -> solana_account::Account {
    let mut account = mint(TOKEN_2022, s.holder);
    account.data.resize(166, 0);
    account.data[165] = 1;
    account.data.extend_from_slice(&extension.to_le_bytes());
    account
        .data
        .extend_from_slice(&u16::try_from(value.len()).unwrap().to_le_bytes());
    account.data.extend_from_slice(value);
    account.lamports = Rent::default().minimum_balance(account.data.len());
    account
}

pub fn extension_scenario(interface: u8) -> Scenario {
    let mut s = Scenario::new(TOKEN_2022);
    s.args.interface = interface;
    s.record = find_handshake_pda(&s.mint, interface, 0).0;
    let mut value = s.holder.as_ref().to_vec();
    value.extend_from_slice(s.mint.as_ref());
    // Empty name/symbol/URI/additional_metadata for TokenMetadata;
    // zero size/max_size for TokenGroup. Both occupy 16 bytes here.
    value.extend_from_slice(&[0; 16]);
    s.store(
        s.mint,
        extension_mint(&s, if interface == 1 { 19 } else { 21 }, &value),
    );
    s
}
