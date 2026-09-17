use {
    crate::{
        events,
        token::{
            AUTHORITY_TYPE_ACCOUNT_OWNER, AUTHORITY_TYPE_CLOSE_ACCOUNT, TOKEN_2022_PROGRAM_ID,
            authority_update, validate_mint,
        },
    },
    pinocchio::{
        AccountView, Address, ProgramResult,
        cpi::{Seed, Signer},
        error::ProgramError,
        sysvars::{Sysvar, clock::Clock, rent::Rent},
    },
    pinocchio_system::instructions::{Allocate, Assign, CreateAccount, Transfer},
    token_authority_handshake_interface::{
        MAX_WINDOW, MIN_COOLING,
        error::HandshakeError as Error,
        events::{EventContext, HandshakeEvent, Proposed},
        pda::HANDSHAKE_SEED,
        state::{
            Handshake, INTERFACE_GROUP, INTERFACE_METADATA, INTERFACE_SET_AUTHORITY, MODE_RENOUNCE,
            MODE_TRANSFER,
        },
    },
    wincode::ZeroCopy,
};

/// Creates the handshake record and proves that `current_authority` holds the authority.
pub fn process_propose(
    program_id: &Address,
    accounts: &mut [AccountView],
    interface: u8,
    raw_type: u8,
    receiver: Option<Address>,
    not_before: i64,
    expires_at: i64,
) -> ProgramResult {
    let [
        current_authority,
        payer,
        mint,
        handshake,
        token_program,
        _system_program,
        event_authority,
        self_program,
        signers @ ..,
    ] = accounts
    else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };

    // Dispatch table: interface 0 forwards any mint-level `AuthorityType`;
    // interfaces 1 and 2 have a single authority each and exist only on Token-2022.
    match interface {
        INTERFACE_SET_AUTHORITY => {
            if raw_type == AUTHORITY_TYPE_ACCOUNT_OWNER || raw_type == AUTHORITY_TYPE_CLOSE_ACCOUNT
            {
                return Err(Error::UnsupportedAuthorityType.into());
            }
        }
        INTERFACE_METADATA | INTERFACE_GROUP => {
            if raw_type != 0 {
                return Err(Error::InvalidInterface.into());
            }
            if mint.owner() != &TOKEN_2022_PROGRAM_ID {
                return Err(Error::InvalidTokenProgram.into());
            }
        }
        _ => return Err(Error::InvalidInterface.into()),
    }
    validate_mint(mint, token_program)?;

    if !payer.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }

    let clock = Clock::get()?;
    let now = clock.unix_timestamp;
    let latest_expiry = now
        .checked_add(MAX_WINDOW)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    if expires_at <= now || expires_at > latest_expiry {
        return Err(Error::InvalidWindow.into());
    }
    let (mode, receiver) = match receiver {
        None => {
            let earliest_execute = now
                .checked_add(MIN_COOLING)
                .ok_or(ProgramError::ArithmeticOverflow)?;
            if not_before < earliest_execute {
                return Err(Error::CoolingPeriodTooShort.into());
            }
            (MODE_RENOUNCE, Address::default())
        }
        Some(receiver) => {
            if receiver == Address::default() || &receiver == current_authority.address() {
                return Err(Error::InvalidReceiver.into());
            }
            if not_before != 0 && not_before < now {
                return Err(Error::InvalidWindow.into());
            }
            (MODE_TRANSFER, receiver)
        }
    };
    if not_before >= expires_at {
        return Err(Error::InvalidWindow.into());
    }

    let (expected_address, bump) = Address::find_program_address(
        &[
            HANDSHAKE_SEED,
            mint.address().as_ref(),
            &[interface],
            &[raw_type],
        ],
        program_id,
    );
    if handshake.address() != &expected_address {
        return Err(Error::InvalidHandshakeAccount.into());
    }
    create_record_account(
        program_id,
        payer,
        handshake,
        mint.address(),
        interface,
        raw_type,
        bump,
    )?;

    {
        let mut data = handshake.try_borrow_mut()?;
        let state =
            Handshake::from_bytes_mut(&mut data).map_err(|_| Error::InvalidHandshakeAccount)?;
        state.discriminator = Handshake::DISCRIMINATOR;
        state.bump = bump;
        state.interface = interface;
        state.raw_type = raw_type;
        state.mode = mode;
        state.acknowledged = 0;
        state.padding = [0; 2];
        state.mint.clone_from(mint.address());
        state.token_program.clone_from(token_program.address());
        state.proposer.clone_from(current_authority.address());
        state.receiver = receiver;
        state.rent_payer.clone_from(payer.address());
        state.not_before = not_before.to_le_bytes();
        state.expires_at = expires_at.to_le_bytes();
        state.created_slot = clock.slot.to_le_bytes();
    }

    // Holder proof: a no-op update (current -> current) that the token program
    // only accepts from the current holder of this authority type.
    let current = *current_authority.address();
    authority_update(
        token_program.address(),
        mint,
        current_authority,
        signers,
        interface,
        raw_type,
        Some(&current),
    )?;
    events::emit(
        event_authority,
        self_program,
        HandshakeEvent::Proposed(Proposed {
            context: EventContext {
                handshake: *handshake.address(),
                created_slot: clock.slot,
                mint: *mint.address(),
                interface,
                raw_type,
            },
            token_program: *token_program.address(),
            proposer: current,
            receiver,
            rent_payer: *payer.address(),
            mode,
            not_before,
            expires_at,
        }),
    )
}

/// Creates the record PDA, tolerating lamports sent to the address before `Propose`.
///
/// A plain `CreateAccount` fails on a prefunded address, which would let
/// anyone block proposals for a given authority with a one-lamport transfer.
fn create_record_account(
    program_id: &Address,
    payer: &AccountView,
    handshake: &AccountView,
    mint: &Address,
    interface: u8,
    raw_type: u8,
    bump: u8,
) -> ProgramResult {
    if handshake.data_len() != 0 {
        return Err(Error::ProposalExists.into());
    }

    let rent = Rent::get()?.try_minimum_balance(Handshake::LEN)?;
    let interface_seed = [interface];
    let raw_type_seed = [raw_type];
    let bump_seed = [bump];
    let seeds = [
        Seed::from(HANDSHAKE_SEED),
        Seed::from(mint.as_ref()),
        Seed::from(&interface_seed),
        Seed::from(&raw_type_seed),
        Seed::from(&bump_seed),
    ];
    let signer = Signer::from(&seeds);

    if handshake.lamports() == 0 {
        return CreateAccount {
            from: payer,
            to: handshake,
            lamports: rent,
            space: Handshake::LEN as u64,
            owner: program_id,
        }
        .invoke_signed(&[signer]);
    }

    let shortfall = rent.saturating_sub(handshake.lamports());
    if shortfall > 0 {
        Transfer {
            from: payer,
            to: handshake,
            lamports: shortfall,
        }
        .invoke()?;
    }
    Allocate {
        account: handshake,
        space: Handshake::LEN as u64,
    }
    .invoke_signed(core::slice::from_ref(&signer))?;
    Assign {
        account: handshake,
        owner: program_id,
    }
    .invoke_signed(&[signer])
}
