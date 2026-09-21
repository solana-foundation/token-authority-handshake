import { readFileSync } from 'node:fs';

import { address, type Address, getAddressDecoder, lamports } from '@solana/kit';
import { expect, it } from 'vitest';

import {
    decodeCheckedHandshake,
    fetchCheckedHandshake,
    fetchHandshake,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
} from '../src';
import { propose, setup, TOKEN } from './helpers';

const program = TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS;
const key = (byte: number) => getAddressDecoder().decode(new Uint8Array(32).fill(byte));
const fixtures = JSON.parse(
    readFileSync(new URL('../../../interface/tests/fixtures/wire.json', import.meta.url), 'utf8'),
);
const plausible = new Uint8Array(Buffer.from(fixtures.handshake, 'hex'));

function encoded(programAddress: Address, data: Uint8Array) {
    return {
        address: key(9),
        data,
        executable: false,
        exists: true,
        lamports: lamports(10_000_000n),
        programAddress,
        space: BigInt(data.length),
    } as const;
}

it('requires an existing account and accepts a genuine record', async () => {
    const s = await setup(TOKEN);
    await expect(fetchCheckedHandshake(s.client.rpc, s.handshake)).rejects.toThrow();
    await s.client.sendTransaction([propose(s)]);
    const record = await fetchCheckedHandshake(s.client.rpc, s.handshake);
    expect(record.programAddress).toBe(program);
    expect(record.data).toMatchObject({ mint: s.mint, proposer: s.holder.address, receiver: s.receiver.address });
    expect(decodeCheckedHandshake(encoded(program, plausible)).data.createdSlot).toBe(0x8877665544332211n);
});

it('rejects a forged system-owned account that the generated fetch decodes', async () => {
    const s = await setup(TOKEN);
    const forged = encoded(address('11111111111111111111111111111111'), plausible);
    s.client.svm.setAccount(forged);
    expect((await fetchHandshake(s.client.rpc, forged.address)).data.receiver).toBe(key(0x44));
    await expect(fetchCheckedHandshake(s.client.rpc, forged.address)).rejects.toThrow('Unexpected handshake owner');
});

it('rejects a wrong length or discriminator', () => {
    for (const length of [plausible.length - 1, plausible.length + 1]) {
        const resized = new Uint8Array(length);
        resized.set(plausible.subarray(0, length));
        expect(() => decodeCheckedHandshake(encoded(program, resized))).toThrow('Invalid handshake length');
    }
    const wrongDiscriminator = plausible.slice();
    wrongDiscriminator[0] = 0;
    expect(() => decodeCheckedHandshake(encoded(program, wrongDiscriminator))).toThrow(
        'Invalid handshake discriminator',
    );
});
