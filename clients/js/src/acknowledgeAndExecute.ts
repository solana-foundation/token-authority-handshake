import { type Address } from '@solana/kit';

import {
    type AcknowledgeInput,
    type ExecuteInput,
    getAcknowledgeInstruction,
    getExecuteInstruction,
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
    return [
        getAcknowledgeInstruction({ ...input, multisigSigners: input.receiverMultisigSigners }, config),
        getExecuteInstruction({ ...input, multisigSigners: input.currentAuthorityMultisigSigners }, config),
    ] as const;
}
