import { extendClient, type ExtendedClient } from '@solana/kit';

import * as generated from './generated';

/**
 * Throw unless interface and rawType are u8 integers. The generated u8 codec checks
 * only the range, so 0.5 would silently encode as 0 in instruction data and PDA seeds.
 */
function assertValidSelectors(selectors: { interface: number; rawType: number }): void {
    for (const [name, value] of [
        ['interface', selectors.interface],
        ['rawType', selectors.rawType],
    ] as const) {
        if (!Number.isInteger(value) || value < 0 || value > 255) {
            throw new RangeError(`${name} must be an integer from 0 to 255`);
        }
    }
}

// The wrappers below replace the generated exports of the same name at the package entry.

export const getProposeInstruction: typeof generated.getProposeInstruction = (input, config) => {
    assertValidSelectors(input);
    return generated.getProposeInstruction(input, config);
};

export const findHandshakePda: typeof generated.findHandshakePda = async (seeds, config) => {
    assertValidSelectors(seeds);
    return await generated.findHandshakePda(seeds, config);
};

export const fetchHandshakeFromSeeds: typeof generated.fetchHandshakeFromSeeds = async (rpc, seeds, config) => {
    assertValidSelectors(seeds);
    return await generated.fetchHandshakeFromSeeds(rpc, seeds, config);
};

export const fetchMaybeHandshakeFromSeeds: typeof generated.fetchMaybeHandshakeFromSeeds = async (
    rpc,
    seeds,
    config,
) => {
    assertValidSelectors(seeds);
    return await generated.fetchMaybeHandshakeFromSeeds(rpc, seeds, config);
};

export function tokenAuthorityHandshakeProgram() {
    return <T extends generated.TokenAuthorityHandshakePluginRequirements>(
        client: T,
    ): ExtendedClient<T, { tokenAuthorityHandshake: generated.TokenAuthorityHandshakePlugin }> => {
        const plugin = generated.tokenAuthorityHandshakeProgram()(client).tokenAuthorityHandshake;
        return extendClient(client, {
            tokenAuthorityHandshake: <generated.TokenAuthorityHandshakePlugin>{
                ...plugin,
                instructions: {
                    ...plugin.instructions,
                    propose: input => {
                        assertValidSelectors(input);
                        return plugin.instructions.propose(input);
                    },
                },
                pdas: { handshake: findHandshakePda },
            },
        });
    };
}
