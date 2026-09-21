import { type Address } from '@solana/kit';

import { type Handshake } from './generated';

/**
 * Compare a proposal with the current holder of its exact interface/rawType.
 * The caller reads that authority from the mint and states which one it read;
 * a holder of another interface/rawType throws. A null authority was renounced.
 * This checks holder changes only, not expiry or other execution conditions.
 */
export function isHandshakeStale(
    handshake: Pick<Handshake, 'interface' | 'rawType' | 'proposer'>,
    current: Pick<Handshake, 'interface' | 'rawType'> & { authority: Address | null },
): boolean {
    if (handshake.interface !== current.interface || handshake.rawType !== current.rawType) {
        throw new Error('Authority read for a different interface or raw type');
    }
    return handshake.proposer !== current.authority;
}
