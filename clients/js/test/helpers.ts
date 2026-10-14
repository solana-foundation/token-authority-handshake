import path from 'node:path';

import { getCreateAccountInstruction } from '@solana-program/system';
import {
    AuthorityType,
    getInitializeMint2Instruction,
    getInitializeMultisig2Instruction,
    TOKEN_2022_PROGRAM_ADDRESS,
} from '@solana-program/token-2022';
import {
    type Address,
    type Instruction,
    address,
    appendTransactionMessageInstructions,
    createClient,
    createTransactionMessage,
    generateKeyPairSigner,
    lamports,
    pipe,
    setTransactionMessageConfig,
    setTransactionMessageFeePayerSigner,
    signTransactionMessageWithSigners,
} from '@solana/kit';
import { litesvm } from '@solana/kit-plugin-litesvm';
import { airdropSigner, generatedSigner } from '@solana/kit-plugin-signer';

import {
    findHandshakePda,
    getProposeInstruction,
    type ProposeInput,
    TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
} from '../src';

export const TOKEN = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA');
export const DAY = 86_400n;
const deploy = path.resolve(__dirname, '../../../target/deploy');

export async function setup(tokenProgram: Address) {
    const client = await createClient()
        .use(generatedSigner())
        .use(litesvm({ transactionConfig: { version: 1 } }))
        .use(airdropSigner(lamports(1_000_000_000n)));
    client.svm.addProgramFromFile(
        TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS,
        path.join(deploy, 'token_authority_handshake_program.so'),
    );
    client.svm.addProgramFromFile(TOKEN_2022_PROGRAM_ADDRESS, path.join(deploy, 'spl_token_2022-11.0.0.so'));
    const [holder, receiver, mint] = await Promise.all([
        generateKeyPairSigner(),
        generateKeyPairSigner(),
        generateKeyPairSigner(),
    ]);
    await client.sendTransaction([
        getCreateAccountInstruction({
            payer: client.payer,
            newAccount: mint,
            lamports: await client.rpc.getMinimumBalanceForRentExemption(82n).send(),
            space: 82n,
            programAddress: tokenProgram,
        }),
        getInitializeMint2Instruction(
            { mint: mint.address, decimals: 6, mintAuthority: holder.address, freezeAuthority: null },
            { programAddress: tokenProgram },
        ),
    ]);
    const [handshake] = await findHandshakePda({ mint: mint.address, interface: 0, rawType: 0 });
    return { client, holder, receiver, mint: mint.address, handshake, tokenProgram };
}

type Scenario = Awaited<ReturnType<typeof setup>>;

export function proposeInput(s: Scenario, overrides: Partial<ProposeInput> = {}): ProposeInput {
    return {
        currentAuthority: s.holder,
        payer: s.client.payer,
        mint: s.mint,
        handshake: s.handshake,
        tokenProgram: s.tokenProgram,
        interface: 0,
        rawType: AuthorityType.MintTokens,
        receiver: s.receiver.address,
        notBefore: 0,
        expiresAt: s.client.svm.getClock().unixTimestamp + DAY,
        ...overrides,
    };
}

export function propose(s: Scenario, overrides: Partial<ProposeInput> = {}) {
    return getProposeInstruction(proposeInput(s, overrides));
}

export function executeInput(s: Scenario, createdSlot: bigint) {
    return {
        currentAuthority: s.holder,
        mint: s.mint,
        handshake: s.handshake,
        rentPayer: s.client.payer.address,
        tokenProgram: s.tokenProgram,
        createdSlot,
    };
}

export async function sign(s: Scenario, instructions: readonly Instruction[]) {
    const message = pipe(
        createTransactionMessage({ version: 1 }),
        tx => setTransactionMessageFeePayerSigner(s.client.payer, tx),
        tx => s.client.svm.setTransactionMessageLifetimeUsingLatestBlockhash(tx),
        tx => appendTransactionMessageInstructions(instructions, tx),
        // Unset v1 limits are zero, not runtime defaults.
        tx =>
            setTransactionMessageConfig(
                { computeUnitLimit: 1_400_000, loadedAccountsDataSizeLimit: 64 * 1024 * 1024 },
                tx,
            ),
    );
    return await signTransactionMessageWithSigners(message);
}

export async function sendSigned(s: Scenario, instructions: readonly Instruction[]) {
    // Submit directly so failure exercises SVM rollback, not planner simulation.
    return s.client.svm.sendTransaction(await sign(s, instructions));
}

export async function createTwoOfTwoMultisig(s: Scenario, owner: Address) {
    const [multisig, first, second] = await Promise.all([
        generateKeyPairSigner(),
        generateKeyPairSigner(),
        generateKeyPairSigner(),
    ]);
    await s.client.sendTransaction([
        getCreateAccountInstruction({
            payer: s.client.payer,
            newAccount: multisig,
            lamports: await s.client.rpc.getMinimumBalanceForRentExemption(355n).send(),
            space: 355n,
            programAddress: owner,
        }),
        getInitializeMultisig2Instruction(
            { multisig: multisig.address, m: 2, signers: [first.address, second.address] },
            { programAddress: owner },
        ),
    ]);
    return { multisig, first, second };
}
