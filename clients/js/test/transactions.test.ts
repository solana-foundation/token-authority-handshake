import {
    AuthorityType,
    fetchMint,
    getSetAuthorityInstruction,
    TOKEN_2022_PROGRAM_ADDRESS,
} from '@solana-program/token-2022';
import { some, unwrapOption } from '@solana/kit';
import { expect, it } from 'vitest';

import {
    fetchHandshake,
    getAcknowledgeInstruction,
    getCancelInstruction,
    getExecuteInstruction,
    getExpireInstruction,
    isHandshakeStale,
} from '../src';
import { DAY, executeInput, propose, setup, TOKEN } from './helpers';

it.each([TOKEN, TOKEN_2022_PROGRAM_ADDRESS])(
    'transfers with three separately signed transactions: %s',
    async tokenProgram => {
        const s = await setup(tokenProgram);
        await s.client.sendTransaction([propose(s)]);
        const record = (await fetchHandshake(s.client.rpc, s.handshake)).data;
        expect(record).toMatchObject({
            mint: s.mint,
            tokenProgram,
            proposer: s.holder.address,
            receiver: s.receiver.address,
            rentPayer: s.client.payer.address,
            acknowledged: 0,
        });
        await s.client.sendTransaction([
            getAcknowledgeInstruction({
                receiver: s.receiver,
                handshake: s.handshake,
                createdSlot: record.createdSlot,
            }),
        ]);
        expect((await fetchHandshake(s.client.rpc, s.handshake)).data.acknowledged).toBe(1);
        expect((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority).toEqual(some(s.holder.address));
        await s.client.sendTransaction([getExecuteInstruction(executeInput(s, record.createdSlot))]);
        expect(s.client.svm.getAccount(s.handshake).exists).toBe(false);
        expect((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority).toEqual(some(s.receiver.address));
    },
);

it('detects a stale proposal and cancels it with the new holder', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    await s.client.sendTransaction([propose(s)]);
    const record = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const currentAuthority = async () => unwrapOption((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority);
    const current = async () => ({
        interface: 0,
        rawType: AuthorityType.MintTokens,
        authority: await currentAuthority(),
    });
    expect(isHandshakeStale(record, await current())).toBe(false);
    expect(() =>
        isHandshakeStale(record, { ...record, rawType: AuthorityType.FreezeAccount, authority: record.proposer }),
    ).toThrow('different interface or raw type');
    expect(() => isHandshakeStale(record, { ...record, interface: 1, authority: record.proposer })).toThrow(
        'different interface or raw type',
    );
    await s.client.sendTransaction([
        getSetAuthorityInstruction(
            {
                owned: s.mint,
                owner: s.holder,
                authorityType: AuthorityType.MintTokens,
                newAuthority: s.receiver.address,
            },
            { programAddress: s.tokenProgram },
        ),
    ]);
    expect(isHandshakeStale(record, await current())).toBe(true);
    await s.client.sendTransaction([
        getCancelInstruction({
            ...executeInput(s, record.createdSlot),
            currentAuthority: s.receiver,
        }),
    ]);
    expect(s.client.svm.getAccount(s.handshake).exists).toBe(false);
    expect(await currentAuthority()).toBe(s.receiver.address);
});

it('submits Expire with only the fee payer signing', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    await s.client.sendTransaction([propose(s)]);
    const record = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const clock = s.client.svm.getClock();
    clock.unixTimestamp = record.expiresAt + 1n;
    s.client.svm.setClock(clock);
    await s.client.sendTransaction([getExpireInstruction({ handshake: s.handshake, rentPayer: record.rentPayer })]);
    expect(s.client.svm.getAccount(s.handshake).exists).toBe(false);
    expect((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority).toEqual(some(s.holder.address));
});

it('submits a renouncement with a null receiver', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const notBefore = s.client.svm.getClock().unixTimestamp + DAY;
    await s.client.sendTransaction([propose(s, { receiver: null, notBefore, expiresAt: notBefore + DAY })]);
    const record = (await fetchHandshake(s.client.rpc, s.handshake)).data;
    const clock = s.client.svm.getClock();
    clock.unixTimestamp = notBefore + 1n;
    s.client.svm.setClock(clock);
    await s.client.sendTransaction([getExecuteInstruction(executeInput(s, record.createdSlot))]);
    const currentAuthority = unwrapOption((await fetchMint(s.client.rpc, s.mint)).data.mintAuthority);
    expect(currentAuthority).toBeNull();
    expect(
        isHandshakeStale(record, { interface: 0, rawType: AuthorityType.MintTokens, authority: currentAuthority }),
    ).toBe(true);
    expect(s.client.svm.getAccount(s.handshake).exists).toBe(false);
});
