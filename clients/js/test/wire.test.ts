import { readFileSync } from 'node:fs';

import { createNoopSigner, getAddressDecoder, SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM, SolanaError } from '@solana/kit';
import { expect, it } from 'vitest';

import {
    getAcknowledgeInstruction,
    getCancelInstruction,
    getDeclineInstruction,
    getExecuteInstruction,
    getExpireInstruction,
    getHandshakeDecoder,
    getHandshakeEncoder,
    getProposeInstruction,
    getTokenAuthorityHandshakeErrorMessage,
    isTokenAuthorityHandshakeError,
    MAX_WINDOW,
    TOKEN_AUTHORITY_HANDSHAKE_ERROR__INVALID_INTERFACE,
    TOKEN_AUTHORITY_HANDSHAKE_ERROR__INVALID_RECEIVER,
    TOKEN_AUTHORITY_HANDSHAKE_ERROR__PROPOSAL_EXISTS,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
} from '../src';

// The interface and Rust client read these same frozen examples.
const fixtures = JSON.parse(
    readFileSync(new URL('../../../interface/tests/fixtures/wire.json', import.meta.url), 'utf8'),
);
const key = (byte: number) => getAddressDecoder().decode(new Uint8Array(32).fill(byte));
const bytes = (name: string) => new Uint8Array(Buffer.from(fixtures[name], 'hex'));

it('instruction builders match the interface golden bytes', () => {
    // Account addresses are placeholders: this test checks instruction data only.
    const account = key(1);
    const accounts = {
        currentAuthority: account,
        payer: createNoopSigner(account),
        mint: account,
        handshake: account,
        rentPayer: account,
        tokenProgram: account,
    };
    const createdSlot = 0x0807060504030201n;
    const propose = { ...accounts, notBefore: -1n, expiresAt: 0x0807060504030201n };
    const vectors = [
        ['propose_none', getProposeInstruction({ ...propose, interface: 0, rawType: 255, receiver: null })],
        ['propose_some', getProposeInstruction({ ...propose, interface: 2, rawType: 0, receiver: key(0x42) })],
        ['acknowledge', getAcknowledgeInstruction({ receiver: account, handshake: account, createdSlot })],
        ['execute', getExecuteInstruction({ ...accounts, createdSlot })],
        ['cancel', getCancelInstruction(accounts)],
        ['expire', getExpireInstruction(accounts)],
        ['decline', getDeclineInstruction({ ...accounts, receiver: account, createdSlot })],
    ] as const;
    for (const [name, instruction] of vectors) {
        expect(new Uint8Array(instruction.data), name).toEqual(bytes(name));
    }
});

it('the Handshake codec matches the interface golden bytes', () => {
    const expected = {
        discriminator: 1,
        bump: 254,
        interface: 0,
        rawType: 255,
        mode: 0,
        acknowledged: 1,
        padding: [0, 0],
        mint: key(0x11),
        tokenProgram: key(0x22),
        proposer: key(0x33),
        receiver: key(0x44),
        rentPayer: key(0x55),
        notBefore: -2n,
        expiresAt: 0x0807060504030201n,
        // Larger than i64::MAX and JavaScript's safe integer range.
        createdSlot: 0x8877665544332211n,
    };
    expect(getHandshakeDecoder().decode(bytes('handshake'))).toEqual(expected);
    expect(new Uint8Array(getHandshakeEncoder().encode(expected))).toEqual(bytes('handshake'));
});

it('maximum proposal lifetime matches the shared contract', () => {
    expect(MAX_WINDOW).toBe(BigInt(fixtures.max_window));
});

it('distinguishes handshake errors from propagated System and Token errors', () => {
    // RPC identifies the outer instruction even when its CPI failed.
    const transaction = { instructions: [{ programAddress: TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS }] };
    for (const [cpiCode, handshakeCode, ownCode] of [
        [0, TOKEN_AUTHORITY_HANDSHAKE_ERROR__INVALID_INTERFACE, 6000], // System: AccountAlreadyInUse.
        [4, TOKEN_AUTHORITY_HANDSHAKE_ERROR__INVALID_RECEIVER, 6004], // Token: OwnerMismatch.
        [0, TOKEN_AUTHORITY_HANDSHAKE_ERROR__PROPOSAL_EXISTS, 6019], // Explicit duplicate proposal error.
    ] as const) {
        const cpiError = new SolanaError(SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM, { index: 0, code: cpiCode });
        const ownError = new SolanaError(SOLANA_ERROR__INSTRUCTION_ERROR__CUSTOM, { index: 0, code: ownCode });
        expect(isTokenAuthorityHandshakeError(cpiError, transaction, handshakeCode)).toBe(false);
        expect(isTokenAuthorityHandshakeError(ownError, transaction, handshakeCode)).toBe(true);
        // Without a code, the generated predicate matched any custom error at the instruction.
        // @ts-expect-error The code is required.
        expect(() => isTokenAuthorityHandshakeError(cpiError, transaction)).toThrow('error code is required');
    }
    expect(getTokenAuthorityHandshakeErrorMessage(TOKEN_AUTHORITY_HANDSHAKE_ERROR__PROPOSAL_EXISTS)).toBe(
        'Proposal already exists',
    );
});
