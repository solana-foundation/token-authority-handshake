import { type Address, type SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM, type SolanaError } from '@solana/kit';

import { isTokenAuthorityHandshakeError as isGeneratedError, type TokenAuthorityHandshakeError } from './generated';

/**
 * Match one handshake error code at a handshake instruction. Replaces the generated
 * export, whose optional code also matched propagated System or Token custom errors.
 */
export function isTokenAuthorityHandshakeError<TProgramErrorCode extends TokenAuthorityHandshakeError>(
    error: unknown,
    transactionMessage: { instructions: Record<number, { programAddress: Address }> },
    code: TProgramErrorCode,
): error is SolanaError<typeof SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM> &
    Readonly<{ context: Readonly<{ code: TProgramErrorCode }> }> {
    if (code === undefined) throw new Error('A handshake error code is required');
    return isGeneratedError(error, transactionMessage, code);
}
