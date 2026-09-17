import { type Address } from '@solana/kit';

import { type Handshake } from './generated';

/**
 * Compare a proposal with the current holder of its exact interface/rawType.
 * The caller reads that authority from the mint; null means it was renounced.
 * This checks holder changes only, not expiry or other execution conditions.
 */
export function isHandshakeStale(handshake: Pick<Handshake, 'proposer'>, currentAuthority: Address | null): boolean {
    return handshake.proposer !== currentAuthority;
}
