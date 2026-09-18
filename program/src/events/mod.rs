mod cpi;

use {
    pinocchio::{AccountView, Address, ProgramResult},
    token_authority_handshake_interface::{
        ID,
        events::{EVENT_BUFFER_LEN, EventContext, HandshakeEvent},
        pda::{EVENT_AUTHORITY, EVENT_AUTHORITY_BUMP},
        state::Handshake,
    },
};

pub const TRANSPORT: cpi::EventCpi = cpi::EventCpi {
    program_id: ID,
    authority: EVENT_AUTHORITY,
    bump: EVENT_AUTHORITY_BUMP,
};
pub use token_authority_handshake_interface::events::EVENT_CPI_PREFIX as PREFIX;

pub fn context(handshake: &Address, state: &Handshake) -> EventContext {
    EventContext {
        handshake: *handshake,
        created_slot: u64::from_le_bytes(state.created_slot),
        mint: state.mint,
        interface: state.interface,
        raw_type: state.raw_type,
    }
}

pub fn emit(
    authority: &AccountView,
    self_program: &AccountView,
    event: HandshakeEvent,
) -> ProgramResult {
    let mut data = [0; EVENT_BUFFER_LEN];
    let length = event.pack(&mut data)?;
    TRANSPORT.emit(authority, self_program, &data[..length])
}
