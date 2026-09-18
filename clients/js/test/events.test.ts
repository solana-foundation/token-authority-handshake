import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

import {
    AccountRole,
    address,
    getAddressDecoder,
    getProgramDerivedAddress,
    getCompiledTransactionMessageDecoder,
    getTransactionEncoder,
} from '@solana/kit';
import { expect, it } from 'vitest';

import {
    decodeHandshakeEvent,
    EVENT_CPI_PREFIX,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
    fetchHandshake,
    getAcknowledgeAndExecuteInstructions,
    getProposedEventEncoder,
    parseProposedEvent,
    getAcknowledgedEventEncoder,
    parseAcknowledgedEvent,
    getExecutedEventEncoder,
    parseExecutedEvent,
    getCancelledEventEncoder,
    parseCancelledEvent,
    getExpiredEventEncoder,
    parseExpiredEvent,
    getDeclinedEventEncoder,
    parseDeclinedEvent,
} from '../src';
import { executeInput, propose, setup, sign, TOKEN } from './helpers';

const key = (byte: number) => getAddressDecoder().decode(new Uint8Array(32).fill(byte));
const fixtures = JSON.parse(
    readFileSync(new URL('../../../interface/tests/fixtures/events.json', import.meta.url), 'utf8'),
);
const program = TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS;
const context = { handshake: key(0x11), createdSlot: 0x8877665544332211n, mint: key(0x22), interface: 2, rawType: 0 };

it('generated event codecs and public decoder match the Rust golden bytes', () => {
    const proposed = {
        context,
        tokenProgram: key(0x33),
        proposer: key(0x44),
        receiver: key(0x55),
        rentPayer: key(0x66),
        mode: 0,
        notBefore: -2n,
        expiresAt: 0x0807060504030201n,
    };
    const acknowledged = { context, receiver: key(0x55) };
    const executed = { context, previousAuthority: key(0x44), receiver: key(0x55), mode: 0, rentPayer: key(0x66) };
    const cancelled = { context, cancelledBy: key(0x77), rentPayer: key(0x66) };
    const expired = { context, rentPayer: key(0x66) };
    const declined = { context, receiver: key(0x55), rentPayer: key(0x66) };
    const cases = [
        {
            name: 'Proposed',
            expected: proposed,
            encoded: getProposedEventEncoder().encode(proposed),
            parse: parseProposedEvent,
        },
        {
            name: 'Acknowledged',
            expected: acknowledged,
            encoded: getAcknowledgedEventEncoder().encode(acknowledged),
            parse: parseAcknowledgedEvent,
        },
        {
            name: 'Executed',
            expected: executed,
            encoded: getExecutedEventEncoder().encode(executed),
            parse: parseExecutedEvent,
        },
        {
            name: 'Cancelled',
            expected: cancelled,
            encoded: getCancelledEventEncoder().encode(cancelled),
            parse: parseCancelledEvent,
        },
        {
            name: 'Expired',
            expected: expired,
            encoded: getExpiredEventEncoder().encode(expired),
            parse: parseExpiredEvent,
        },
        {
            name: 'Declined',
            expected: declined,
            encoded: getDeclinedEventEncoder().encode(declined),
            parse: parseDeclinedEvent,
        },
    ];
    // Literal offsets independently pin the 8-byte prefix and 8-byte event discriminator.
    for (const { name, expected, encoded, parse } of cases) {
        const bytes = new Uint8Array(Buffer.from(fixtures[name], 'hex'));
        expect(bytes.slice(8, 16)).toEqual(
            new Uint8Array(createHash('sha256').update(`event:${name}`).digest().subarray(0, 8)),
        );
        expect(new Uint8Array([...EVENT_CPI_PREFIX, ...encoded])).toEqual(bytes);
        expect(parse(bytes.slice(8))).toEqual(expected);
        expect(decodeHandshakeEvent(program, bytes)).toEqual({ __kind: name, ...expected });
        expect(() => decodeHandshakeEvent(key(0x99), bytes)).toThrow('Unexpected event program');
        const unknown = bytes.slice();
        unknown.fill(0, 8, 16);
        const badPrefix = bytes.slice();
        badPrefix[7] ^= 1;
        for (const invalid of [
            unknown,
            badPrefix,
            bytes.slice(0, 15),
            bytes.slice(0, -1),
            new Uint8Array([...bytes, 0]),
        ]) {
            expect(() => decodeHandshakeEvent(program, invalid)).toThrow();
        }
    }
});

it('builders supply the canonical event authority and deployed program', async () => {
    const [authority, bump] = await getProgramDerivedAddress({
        programAddress: program,
        seeds: [new TextEncoder().encode('__event_authority')],
    });
    expect(authority).toBe(address('EzMuJD4DULJaTjnJNNBiKfiwYrrM1iuFPiyGCzwrqg2N'));
    expect(bump).toBe(253);
    const s = await setup(TOKEN);
    const accounts = propose(s).accounts.slice(-2);
    expect(accounts.map(account => [account.address, account.role])).toEqual([
        [authority, AccountRole.READONLY],
        [program, AccountRole.READONLY],
    ]);
});

it('decodes committed inner events and measures composed transaction overhead', async () => {
    const s = await setup(TOKEN);
    const transaction = await sign(s, [propose(s)]);
    const proposed = s.client.svm.sendTransaction(transaction);
    if ('err' in proposed) throw new Error(proposed.toString());
    const keys = getCompiledTransactionMessageDecoder().decode(transaction.messageBytes).staticAccounts;
    const eventIx = proposed
        .innerInstructions()
        .flat()
        .filter(inner => keys[inner.instruction().programIdIndex()] === program);
    expect(eventIx).toHaveLength(1);
    expect(decodeHandshakeEvent(program, eventIx[0].instruction().data())).toMatchObject({
        __kind: 'Proposed',
        context: { handshake: s.handshake, mint: s.mint },
        proposer: s.holder.address,
    });
    const { createdSlot } = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const instructions = getAcknowledgeAndExecuteInstructions({
        ...executeInput(s, createdSlot),
        receiver: s.receiver,
    });
    const composed = await sign(s, instructions);
    // Compare the same outer instructions with only the two event account references removed.
    const withoutEvents = await sign(
        s,
        instructions.map(ix => ({ ...ix, accounts: ix.accounts.slice(0, -2) })),
    );
    const withSize = getTransactionEncoder().encode(composed).length;
    const withoutSize = getTransactionEncoder().encode(withoutEvents).length;
    expect(withSize - withoutSize).toBe(36); // One new 32-byte key and two indices per instruction.
    expect(withSize).toBeLessThanOrEqual(1232);
    const result = s.client.svm.sendTransaction(composed);
    if ('err' in result) throw new Error(result.toString());
    const composedKeys = getCompiledTransactionMessageDecoder().decode(composed.messageBytes).staticAccounts;
    const events = result
        .innerInstructions()
        .flat()
        .filter(inner => composedKeys[inner.instruction().programIdIndex()] === program);
    expect(events.map(inner => decodeHandshakeEvent(program, inner.instruction().data()).__kind)).toEqual([
        'Acknowledged',
        'Executed',
    ]);
});

it('rolls back a signed Propose when final event validation fails', async () => {
    const s = await setup(TOKEN);
    const ix = propose(s, { eventAuthority: s.receiver.address });
    const before = s.client.svm.getAccount(s.handshake);
    const mintBefore = s.client.svm.getAccount(s.mint);
    const transaction = await sign(s, [ix]);
    const result = s.client.svm.sendTransaction(transaction);
    expect('err' in result).toBe(true);
    if (!('err' in result)) throw new Error('Invalid event authority should fail');
    const keys = getCompiledTransactionMessageDecoder().decode(transaction.messageBytes).staticAccounts;
    const tokenCpi = result
        .meta()
        .innerInstructions()
        .flat()
        .find(inner => keys[inner.instruction().programIdIndex()] === TOKEN);
    expect(tokenCpi).toBeDefined();
    expect(tokenCpi!.instruction().data().slice(0, 3)).toEqual(new Uint8Array([6, 0, 1])); // SetAuthority / MintTokens / Some.
    expect(result.toString()).toContain('InvalidSeeds');
    expect(s.client.svm.getAccount(s.handshake)).toEqual(before);
    expect(s.client.svm.getAccount(s.mint)).toEqual(mintBefore);
});
