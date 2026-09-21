import { fetchMint, TOKEN_2022_PROGRAM_ADDRESS } from '@solana-program/token-2022';
import {
    AccountRole,
    containsBytes,
    address,
    createNoopSigner,
    getAddressDecoder,
    isSolanaError,
    signatureBytes,
    SOLANA_ERROR__TRANSACTION_ERROR__SIGNATURE_FAILURE,
    some,
} from '@solana/kit';
import { getSolanaErrorFromLiteSvmFailure } from '@solana/kit-plugin-litesvm';
import { expect, it } from 'vitest';

import {
    fetchHandshake,
    EVENT_CPI_PREFIX,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
    getAcknowledgeAndExecuteInstructions,
    isTokenAuthorityHandshakeError,
    TOKEN_AUTHORITY_HANDSHAKE_ERROR__TOO_EARLY,
} from '../src';
import { createTwoOfTwoMultisig, executeInput, propose, sendSigned, setup, sign, TOKEN } from './helpers';

const key = (byte: number) => getAddressDecoder().decode(new Uint8Array(32).fill(byte));

it('builds Acknowledge and Execute with the correct accounts and signers', () => {
    // docs/spec.md, Appendix A: one-byte instruction tag followed by created_slot as u64 LE.
    const acknowledgeDiscriminator = 1;
    const executeDiscriminator = 2;
    // Distinct bytes make incorrect byte order visible; the value also exceeds Number's safe integer range.
    const createdSlot = 0x8877665544332211n;
    const createdSlotLe = [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
    const receiverMember = createNoopSigner(key(6));
    const holderMember = createNoopSigner(key(7));
    const programAddress = TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS;
    const input = {
        receiver: key(1),
        currentAuthority: key(2),
        mint: key(3),
        handshake: key(4),
        rentPayer: key(5),
        tokenProgram: key(9),
        createdSlot,
        receiverMultisigSigners: [receiverMember],
        currentAuthorityMultisigSigners: [holderMember],
    };
    const [acknowledge, execute] = getAcknowledgeAndExecuteInstructions(input);
    expect(getAcknowledgeAndExecuteInstructions(input, { programAddress })).toEqual([acknowledge, execute]);
    expect(() => getAcknowledgeAndExecuteInstructions(input, { programAddress: key(8) })).toThrow(
        'Unsupported handshake program address',
    );
    expect(acknowledge.programAddress).toBe(programAddress);
    expect(execute.programAddress).toBe(programAddress);
    expect([...acknowledge.data]).toEqual([acknowledgeDiscriminator, ...createdSlotLe]);
    expect([...execute.data]).toEqual([executeDiscriminator, ...createdSlotLe]);
    expect(acknowledge.accounts.map(account => [account.address, account.role])).toEqual([
        [key(1), AccountRole.READONLY],
        [key(4), AccountRole.WRITABLE],
        [address('EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N'), AccountRole.READONLY],
        [TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS, AccountRole.READONLY],
        [receiverMember.address, AccountRole.READONLY_SIGNER],
    ]);
    expect(execute.accounts.map(account => [account.address, account.role])).toEqual([
        [key(2), AccountRole.READONLY],
        [key(3), AccountRole.WRITABLE],
        [key(4), AccountRole.WRITABLE],
        [key(5), AccountRole.WRITABLE],
        [key(9), AccountRole.READONLY],
        [address('EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N'), AccountRole.READONLY],
        [TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS, AccountRole.READONLY],
        [holderMember.address, AccountRole.READONLY_SIGNER],
    ]);
});

it('rolls back Acknowledge when Execute fails', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const start = s.client.svm.getClock().unixTimestamp;
    // Acknowledge can succeed now; the future execution window makes only Execute fail.
    await s.client.sendTransaction([propose(s, { notBefore: start + 10n })]);
    const { createdSlot } = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const instructions = getAcknowledgeAndExecuteInstructions({
        ...executeInput(s, createdSlot),
        receiver: s.receiver,
    });
    const recordBefore = s.client.svm.getAccount(s.handshake);
    const mintBefore = s.client.svm.getAccount(s.mint);
    const failed = await sendSigned(s, instructions);
    expect('err' in failed).toBe(true);
    if (!('err' in failed)) throw new Error('Execute should be too early');
    // The second instruction failed, so Acknowledge ran successfully before the rollback.
    expect(failed.err()).toMatchObject({ index: 1 });
    // A valid event remains in the failed transaction's trace, so decoding alone
    // must never be treated as proof of a committed acknowledgment.
    expect(
        failed
            .meta()
            .innerInstructions()[0]
            .some(inner => containsBytes(inner.instruction().data(), EVENT_CPI_PREFIX, 0)),
    ).toBe(true);
    expect(
        isTokenAuthorityHandshakeError(
            getSolanaErrorFromLiteSvmFailure(failed),
            { instructions },
            TOKEN_AUTHORITY_HANDSHAKE_ERROR__TOO_EARLY,
        ),
    ).toBe(true);
    expect(s.client.svm.getAccount(s.handshake)).toEqual(recordBefore);
    expect(s.client.svm.getAccount(s.mint)).toEqual(mintBefore);
    expect((await fetchHandshake(s.client.rpc, s.handshake)).data.acknowledged).toBe(0);
});

it('rejects an invalid receiver signature before executing', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    await s.client.sendTransaction([propose(s)]);
    const record = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const recordBefore = s.client.svm.getAccount(s.handshake);
    const mintBefore = s.client.svm.getAccount(s.mint);
    const transaction = await sign(
        s,
        getAcknowledgeAndExecuteInstructions({
            ...executeInput(s, record.createdSlot),
            receiver: s.receiver,
        }),
    );
    const rejected = s.client.svm.sendTransaction({
        ...transaction,
        signatures: { ...transaction.signatures, [s.receiver.address]: signatureBytes(new Uint8Array(64)) },
    });
    expect('err' in rejected).toBe(true);
    if (!('err' in rejected)) throw new Error('Invalid receiver signature should fail');
    expect(
        isSolanaError(getSolanaErrorFromLiteSvmFailure(rejected), SOLANA_ERROR__TRANSACTION_ERROR__SIGNATURE_FAILURE),
    ).toBe(true);
    expect(s.client.svm.getAccount(s.handshake)).toEqual(recordBefore);
    expect(s.client.svm.getAccount(s.mint)).toEqual(mintBefore);
});

it.each([
    { tokenProgram: TOKEN, multisigOwner: TOKEN_2022_PROGRAM_ADDRESS },
    { tokenProgram: TOKEN_2022_PROGRAM_ADDRESS, multisigOwner: TOKEN },
])(
    'signs atomic transfers with receiver and holder multisig members: $tokenProgram / $multisigOwner',
    async ({ tokenProgram, multisigOwner }) => {
        const s = await setup(tokenProgram);
        const { multisig, first, second } = await createTwoOfTwoMultisig(s, multisigOwner);
        await s.client.sendTransaction([propose(s, { receiver: multisig.address })]);
        const { createdSlot } = (await fetchHandshake(s.client.rpc, s.handshake)).data;
        const accepted = await sendSigned(
            s,
            getAcknowledgeAndExecuteInstructions({
                ...executeInput(s, createdSlot),
                receiver: multisig.address,
                receiverMultisigSigners: [first, second],
            }),
        );
        expect('err' in accepted).toBe(false);
        expect(s.client.svm.getAccount(s.handshake).exists).toBe(false);
        expect((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority).toEqual(some(multisig.address));

        // The receiver is now a multisig holder: prove the members are forwarded on Execute too.
        s.client.svm.expireBlockhash();
        const holderInput = { currentAuthority: multisig.address, multisigSigners: [first, second] };
        await s.client.sendTransaction([propose(s, { ...holderInput, receiver: s.receiver.address })]);
        const next = (await fetchHandshake(s.client.rpc, s.handshake)).data;
        const transferred = await sendSigned(
            s,
            getAcknowledgeAndExecuteInstructions({
                ...executeInput(s, next.createdSlot),
                currentAuthority: multisig.address,
                currentAuthorityMultisigSigners: [first, second],
                receiver: s.receiver,
            }),
        );
        expect('err' in transferred).toBe(false);
        expect((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority).toEqual(some(s.receiver.address));
    },
);
