//! Mint validation and the authority-update CPI.

use {
    alloc::vec::Vec,
    pinocchio::{
        AccountView, Address, ProgramResult,
        cpi::invoke_with_slice,
        error::ProgramError,
        instruction::{InstructionAccount, InstructionView},
    },
    token_authority_handshake_interface::{
        error::HandshakeError as Error,
        state::{INTERFACE_GROUP, INTERFACE_METADATA, INTERFACE_SET_AUTHORITY},
    },
};

/// Byte range of the `mint_authority` COption tag in the base `Mint` layout.
const MINT_AUTHORITY_TAG_RANGE: core::ops::Range<usize> = 0..4;
/// Byte range of the `freeze_authority` COption tag in the base `Mint` layout.
const FREEZE_AUTHORITY_TAG_RANGE: core::ops::Range<usize> = 46..50;
/// Byte offset of `is_initialized` in the base `Mint` layout.
const MINT_IS_INITIALIZED_OFFSET: usize = 45;
/// Size of the base `Mint` layout.
const MINT_BASE_LEN: usize = 82;
/// Offset of the Token-2022 account-type byte for accounts with extensions.
const ACCOUNT_TYPE_OFFSET: usize = 165;
/// `AccountType::Mint` in Token-2022.
const ACCOUNT_TYPE_MINT: u8 = 1;

pub const TOKEN_PROGRAM_ID: Address =
    Address::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN_2022_PROGRAM_ID: Address =
    Address::from_str_const("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
pub const MAX_MULTISIG_SIGNERS: usize = 11;
pub const MULTISIG_LEN: usize = 355;
pub const AUTHORITY_TYPE_ACCOUNT_OWNER: u8 = 2;
pub const AUTHORITY_TYPE_CLOSE_ACCOUNT: u8 = 3;
const MAX_DATA_LEN: usize = 40;

pub fn is_supported_token_program(address: &Address) -> bool {
    address == &TOKEN_PROGRAM_ID || address == &TOKEN_2022_PROGRAM_ID
}

/// Verifies that `mint` is an initialized mint owned by a supported token
/// program and that `token_program` is that program.
///
/// Token-2022 unpacks a `SetAuthority` target as a token account first, so a
/// token account passed here with `raw_type = AccountOwner` would otherwise
/// slip through as a "no-op" with side effects. Both layouts are checked
/// explicitly: a bare 82-byte mint, or an extended account whose account-type
/// byte says `Mint`.
pub fn validate_mint(mint: &AccountView, token_program: &AccountView) -> ProgramResult {
    let owner = mint.owner();
    if !is_supported_token_program(owner) || token_program.address() != owner {
        return Err(Error::InvalidTokenProgram.into());
    }
    let data = mint.try_borrow()?;
    let is_mint = match data.len() {
        MINT_BASE_LEN => true,
        len if len > ACCOUNT_TYPE_OFFSET
            && len != MULTISIG_LEN
            && owner == &TOKEN_2022_PROGRAM_ID =>
        {
            data[ACCOUNT_TYPE_OFFSET] == ACCOUNT_TYPE_MINT
        }
        _ => false,
    };
    // Mint account data encodes COption tags as a little-endian u32:
    // [0, 0, 0, 0] = None, [1, 0, 0, 0] = Some. Other values are invalid.
    if !is_mint
        || data[MINT_IS_INITIALIZED_OFFSET] != 1
        || !matches!(&data[MINT_AUTHORITY_TAG_RANGE], [0, 0, 0, 0] | [1, 0, 0, 0])
        || !matches!(
            &data[FREEZE_AUTHORITY_TAG_RANGE],
            [0, 0, 0, 0] | [1, 0, 0, 0]
        )
    {
        return Err(Error::InvalidMint.into());
    }
    Ok(())
}

/// Issues the authority-update CPI for `(interface, raw_type)` on `mint`,
/// setting the authority to `new_authority`.
///
/// `authority` and `signers` are passed through with their incoming signer
/// flags; the token program decides whether they authorize the change.
pub fn authority_update(
    token_program: &Address,
    mint: &AccountView,
    authority: &AccountView,
    signers: &[AccountView],
    interface: u8,
    raw_type: u8,
    new_authority: Option<&Address>,
) -> ProgramResult {
    let mut data = [0u8; MAX_DATA_LEN];
    let data_len = encode_authority_update(interface, raw_type, new_authority, &mut data)?;
    // Preserve the caller's account order and privileges, including duplicate
    // and extra remaining accounts. The token program decides authorization.
    let account_views: Vec<&AccountView> = core::iter::once(mint)
        .chain(core::iter::once(authority))
        .chain(signers.iter())
        .collect();
    let instruction_accounts: Vec<InstructionAccount> = account_views
        .iter()
        .map(|account| {
            InstructionAccount::new(
                account.address(),
                account.is_writable(),
                account.is_signer(),
            )
        })
        .collect();
    invoke_with_slice(
        &InstructionView {
            program_id: token_program,
            accounts: &instruction_accounts,
            data: &data[..data_len],
        },
        &account_views,
    )
}

fn encode_authority_update(
    interface: u8,
    raw_type: u8,
    new_authority: Option<&Address>,
    buffer: &mut [u8; MAX_DATA_LEN],
) -> Result<usize, ProgramError> {
    match interface {
        INTERFACE_SET_AUTHORITY => {
            buffer[0] = 6;
            buffer[1] = raw_type;
            if let Some(address) = new_authority {
                buffer[2] = 1;
                buffer[3..35].copy_from_slice(address.as_ref());
                Ok(35)
            } else {
                buffer[2] = 0;
                Ok(3)
            }
        }
        INTERFACE_METADATA | INTERFACE_GROUP => {
            let discriminator = if interface == INTERFACE_METADATA {
                // spl-token-metadata-interface: UpdateAuthority discriminator,
                // SHA-256("spl_token_metadata_interface:update_the_authority")[..8].
                [215, 228, 166, 228, 84, 100, 86, 123]
            } else {
                // spl-token-group-interface: UpdateGroupAuthority discriminator,
                // SHA-256("spl_token_group_interface:update_authority")[..8].
                [161, 105, 88, 1, 237, 221, 216, 203]
            };
            buffer[..8].copy_from_slice(&discriminator);
            buffer[8..].copy_from_slice(new_authority.unwrap_or(&Address::default()).as_ref());
            Ok(MAX_DATA_LEN)
        }
        _ => Err(Error::InvalidInterface.into()),
    }
}
