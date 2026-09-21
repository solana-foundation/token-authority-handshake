import { type Address } from '@solana/kit';

import {
    type AcknowledgeInput,
    type ExecuteInput,
    getAcknowledgeInstruction,
    getExecuteInstruction,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
} from './generated';

export type AcknowledgeAndExecuteInput = Omit<ExecuteInput, 'multisigSigners'> & {
    receiver: AcknowledgeInput['receiver'];
    receiverMultisigSigners?: AcknowledgeInput['multisigSigners'];
    currentAuthorityMultisigSigners?: ExecuteInput['multisigSigners'];
};

/**
 * Compose the two instructions for an existing transfer proposal in execution order.
 * Send them in one transaction to make acknowledgment and execution atomic.
 * Pass signers for direct authorities, or addresses and their multisig members.
 */
export function getAcknowledgeAndExecuteInstructions(
    input: AcknowledgeAndExecuteInput,
    config?: { programAddress?: Address },
) {
    if (config?.programAddress !== undefined && config.programAddress !== TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS) {
        throw new Error('Unsupported handshake program address');
    }
    return [
        getAcknowledgeInstruction({ ...input, multisigSigners: input.receiverMultisigSigners }, config),
        getExecuteInstruction({ ...input, multisigSigners: input.currentAuthorityMultisigSigners }, config),
    ] as const;
}
