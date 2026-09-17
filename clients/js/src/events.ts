import {
    containsBytes,
    Endian,
    getU64Encoder,
    type Address,
    type FixedSizeDecoder,
    type ReadonlyUint8Array,
} from '@solana/kit';

import {
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
    TokenAuthorityHandshakeEvent,
    identifyTokenAuthorityHandshakeEvent,
    getProposedEventDecoder,
    type ProposedEvent,
    getAcknowledgedEventDecoder,
    type AcknowledgedEvent,
    getExecutedEventDecoder,
    type ExecutedEvent,
    getCancelledEventDecoder,
    type CancelledEvent,
    getExpiredEventDecoder,
    type ExpiredEvent,
    getDeclinedEventDecoder,
    type DeclinedEvent,
} from './generated';

/**
 * Self-CPI marker matching Anchor's emit_cpi! wire format, without an Anchor dependency.
 * EVENT_IX_TAG encoded as little-endian, followed by the event discriminator and payload.
 * Source: https://docs.rs/anchor-lang/0.32.1/src/anchor_lang/event.rs.html
 */
export const EVENT_CPI_PREFIX = new Uint8Array(getU64Encoder({ endian: Endian.Little }).encode(0x1d9acb512ea545e4n));
const EVENT_DISCRIMINATOR_LEN = 8;
const EVENT_HEADER_LEN = EVENT_CPI_PREFIX.length + EVENT_DISCRIMINATOR_LEN;

export type HandshakeEvent =
    | ({ __kind: 'Proposed' } & ProposedEvent)
    | ({ __kind: 'Acknowledged' } & AcknowledgedEvent)
    | ({ __kind: 'Executed' } & ExecutedEvent)
    | ({ __kind: 'Cancelled' } & CancelledEvent)
    | ({ __kind: 'Expired' } & ExpiredEvent)
    | ({ __kind: 'Declined' } & DeclinedEvent);

/** Decode inner-instruction bytes. Callers must separately require meta.err === null. */
export function decodeHandshakeEvent(programAddress: Address, data: ReadonlyUint8Array): HandshakeEvent {
    if (programAddress !== TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS) {
        throw new Error('Unexpected event program');
    }
    if (data.length < EVENT_HEADER_LEN || !containsBytes(data, EVENT_CPI_PREFIX, 0)) {
        throw new Error('Invalid event envelope');
    }
    const event = data.subarray(EVENT_CPI_PREFIX.length);
    switch (identifyTokenAuthorityHandshakeEvent(event)) {
        case TokenAuthorityHandshakeEvent.Proposed:
            return { __kind: 'Proposed', ...decodeExact(getProposedEventDecoder(), event) };
        case TokenAuthorityHandshakeEvent.Acknowledged:
            return { __kind: 'Acknowledged', ...decodeExact(getAcknowledgedEventDecoder(), event) };
        case TokenAuthorityHandshakeEvent.Executed:
            return { __kind: 'Executed', ...decodeExact(getExecutedEventDecoder(), event) };
        case TokenAuthorityHandshakeEvent.Cancelled:
            return { __kind: 'Cancelled', ...decodeExact(getCancelledEventDecoder(), event) };
        case TokenAuthorityHandshakeEvent.Expired:
            return { __kind: 'Expired', ...decodeExact(getExpiredEventDecoder(), event) };
        case TokenAuthorityHandshakeEvent.Declined:
            return { __kind: 'Declined', ...decodeExact(getDeclinedEventDecoder(), event) };
    }
}

function decodeExact<T>(decoder: FixedSizeDecoder<T>, data: ReadonlyUint8Array): T {
    if (data.length !== decoder.fixedSize) throw new Error('Invalid event length');
    return decoder.decode(data);
}
