import {
    assertAccountExists,
    fetchEncodedAccount,
    type Account,
    type Address,
    type EncodedAccount,
    type FetchAccountConfig,
} from '@solana/kit';

import {
    decodeHandshake,
    getHandshakeDecoder,
    HANDSHAKE_DISCRIMINATOR,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
    type Handshake,
} from './generated';

/**
 * Decode a record after the same owner, length and discriminator checks as the program.
 * The generated decodeHandshake accepts any account bytes; build instructions from this one.
 */
export function decodeCheckedHandshake<TAddress extends string = string>(
    encodedAccount: EncodedAccount<TAddress>,
): Account<Handshake, TAddress> {
    if (encodedAccount.programAddress !== TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS) {
        throw new Error('Unexpected handshake owner');
    }
    if (encodedAccount.data.length !== getHandshakeDecoder().fixedSize) {
        throw new Error('Invalid handshake length');
    }
    if (encodedAccount.data[0] !== HANDSHAKE_DISCRIMINATOR) {
        throw new Error('Invalid handshake discriminator');
    }
    return decodeHandshake(encodedAccount);
}

/** Fetch a record that must exist and pass the decodeCheckedHandshake checks. */
export async function fetchCheckedHandshake<TAddress extends string = string>(
    rpc: Parameters<typeof fetchEncodedAccount>[0],
    address: Address<TAddress>,
    config?: FetchAccountConfig,
): Promise<Account<Handshake, TAddress>> {
    const maybeAccount = await fetchEncodedAccount(rpc, address, config);
    assertAccountExists(maybeAccount);
    return decodeCheckedHandshake(maybeAccount);
}
