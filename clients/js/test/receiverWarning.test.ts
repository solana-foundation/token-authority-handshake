import { AuthorityType, TOKEN_2022_PROGRAM_ADDRESS } from '@solana-program/token-2022';
import { assertAccountExists, fetchEncodedAccount, getProgramDerivedAddress } from '@solana/kit';
import { expect, it } from 'vitest';

import { getHandshakeReceiverWarning, TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS } from '../src';
import { createTwoOfTwoMultisig, setup, TOKEN } from './helpers';

it.each([TOKEN, TOKEN_2022_PROGRAM_ADDRESS])('warns for native multisig receivers owned by %s', async owner => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const { multisig } = await createTwoOfTwoMultisig(s, owner);
    const account = await fetchEncodedAccount(s.client.rpc, multisig.address);
    const target = { interface: 0, rawType: AuthorityType.PermissionedBurn, receiver: multisig.address };
    for (const rawType of [AuthorityType.PermissionedBurn, AuthorityType.ConfidentialTransferMint]) {
        expect(getHandshakeReceiverWarning({ ...target, rawType }, account)).toMatch(
            /Native multisig members cannot exercise .*SetAuthority/,
        );
    }
    expect(getHandshakeReceiverWarning({ ...target, rawType: AuthorityType.MintTokens }, account)).toBeNull();
    for (const iface of [1, 2]) {
        const warning = getHandshakeReceiverWarning({ ...target, interface: iface, rawType: 0 }, account);
        expect(warning).toContain('Native multisig members cannot exercise');
        expect(warning).not.toContain('SetAuthority');
    }
});

it('does not classify direct signers, PDA accounts or token mints as native multisigs', async () => {
    const s = await setup(TOKEN_2022_PROGRAM_ADDRESS);
    const target = { interface: 0, rawType: AuthorityType.PermissionedBurn, receiver: s.receiver.address };
    const missing = await fetchEncodedAccount(s.client.rpc, s.receiver.address);
    expect(missing.exists).toBe(false);
    expect(getHandshakeReceiverWarning(target, missing)).toBeNull();
    const payer = await fetchEncodedAccount(s.client.rpc, s.client.payer.address);
    assertAccountExists(payer);
    expect(getHandshakeReceiverWarning({ ...target, receiver: payer.address }, payer)).toBeNull();
    const mint = await fetchEncodedAccount(s.client.rpc, s.mint);
    expect(getHandshakeReceiverWarning({ ...target, receiver: mint.address }, mint)).toBeNull();
    const [pda] = await getProgramDerivedAddress({
        programAddress: TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
        seeds: ['receiver'],
    });
    // Even a same-sized PDA account is not a native multisig when another program owns it.
    const account = {
        ...payer,
        exists: true as const,
        address: pda,
        data: new Uint8Array(355),
        programAddress: TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
    };
    expect(getHandshakeReceiverWarning({ ...target, receiver: pda }, account)).toBeNull();
    expect(() => getHandshakeReceiverWarning(target, account)).toThrow('Receiver does not match the record');
});
