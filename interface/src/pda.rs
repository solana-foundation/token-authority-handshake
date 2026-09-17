//! Address of the single active proposal for a mint authority.

pub const HANDSHAKE_SEED: &[u8] = b"handshake";

#[cfg(any(target_os = "solana", target_arch = "bpf", feature = "curve25519"))]
pub fn find_handshake_pda(
    mint: &solana_address::Address,
    interface: u8,
    raw_type: u8,
) -> (solana_address::Address, u8) {
    solana_address::Address::find_program_address(
        &[HANDSHAKE_SEED, mint.as_ref(), &[interface], &[raw_type]],
        &crate::ID,
    )
}

#[cfg(feature = "codama")]
#[derive(codama_macros::CodamaPda)]
#[codama(seed(type = string(utf8), value = "handshake"))]
#[codama(seed(name = "mint", type = public_key))]
#[codama(seed(name = "interface", type = number(u8)))]
#[codama(seed(name = "raw_type", type = number(u8)))]
pub struct Handshake;

/// Fixed event signer, derived once for this deployment rather than on-chain.
pub const EVENT_AUTHORITY_SEED: &[u8] = b"__event_authority";
pub const EVENT_AUTHORITY: solana_address::Address =
    solana_address::Address::from_str_const("EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N");
pub const EVENT_AUTHORITY_BUMP: u8 = 253;
