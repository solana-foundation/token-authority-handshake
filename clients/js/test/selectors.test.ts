import { AuthorityType, TOKEN_2022_PROGRAM_ADDRESS } from '@solana-program/token-2022';
import { expect, it } from 'vitest';

import {
    fetchHandshakeFromSeeds,
    fetchMaybeHandshakeFromSeeds,
    findHandshakePda,
    tokenAuthorityHandshakeProgram,
} from '../src';
import { propose, proposeInput, setup } from './helpers';

const message = /must be an integer from 0 to 255/;

it('rejects non-u8 selectors in builders, PDA helpers and seed fetches', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const plugin = s.client.use(tokenAuthorityHandshakeProgram()).tokenAuthorityHandshake;
    for (const value of [0.5, 1.5, -1, 256, Number.NaN, Number.POSITIVE_INFINITY]) {
        for (const selectors of [
            { interface: value, rawType: 0 },
            { interface: 0, rawType: value },
        ]) {
            expect(() => propose(s, selectors)).toThrow(message);
            expect(() => plugin.instructions.propose(proposeInput(s, selectors))).toThrow(message);
            const seeds = { mint: s.mint, ...selectors };
            await expect(findHandshakePda(seeds)).rejects.toThrow(message);
            await expect(plugin.pdas.handshake(seeds)).rejects.toThrow(message);
            await expect(fetchHandshakeFromSeeds(s.client.rpc, seeds)).rejects.toThrow(message);
            await expect(fetchMaybeHandshakeFromSeeds(s.client.rpc, seeds)).rejects.toThrow(message);
        }
    }
});

it('accepts the u8 boundaries', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const plugin = s.client.use(tokenAuthorityHandshakeProgram()).tokenAuthorityHandshake;
    for (const selectors of [
        { interface: 0, rawType: 0 },
        { interface: 255, rawType: 255 },
    ]) {
        for (const { data } of [propose(s, selectors), plugin.instructions.propose(proposeInput(s, selectors))]) {
            expect([data[1], data[2]]).toEqual([selectors.interface, selectors.rawType]);
        }
        const seeds = { mint: s.mint, ...selectors };
        expect(await plugin.pdas.handshake(seeds)).toEqual(await findHandshakePda(seeds));
        expect((await fetchMaybeHandshakeFromSeeds(s.client.rpc, seeds)).exists).toBe(false);
    }
    const [handshake] = await findHandshakePda({ mint: s.mint, interface: 0, rawType: AuthorityType.MintTokens });
    expect(handshake).toBe(s.handshake);
});
