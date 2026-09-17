import { createHash } from 'node:crypto';
import {
    bottomUpTransformerVisitor,
    constantDiscriminatorNode,
    constantValueNodeFromBytes,
    fixedSizeTypeNode,
    hiddenPrefixTypeNode,
    pascalCase,
} from 'codama';

// First byte of Anchor's self-CPI marker, reserved in our u8 instruction namespace.
const EVENT_CPI_TAG = 0xe4;
// Anchor-compatible event type discriminator length.
const EVENT_DISCRIMINATOR_LEN = 8;

// Match interface::events: SHA-256("event:<Rust type name>")[..8].
// Include the discriminator in both identification metadata and the payload codec.
// The outer self-CPI prefix belongs to the client wrapper.
export default function eventDiscriminators() {
    return bottomUpTransformerVisitor([{
        select: '[instructionNode]',
        transform: node => {
            const [discriminator] = node.discriminators ?? [];
            const argument = node.arguments?.find(argument => argument.name === discriminator?.name);
            if (
                node.discriminators?.length !== 1
                || discriminator?.kind !== 'fieldDiscriminatorNode'
                || discriminator.offset !== 0
                || argument !== node.arguments?.[0]
                || argument?.type.kind !== 'numberTypeNode'
                || argument.type.format !== 'u8'
                || argument.defaultValue?.kind !== 'numberValueNode'
            ) {
                throw new Error(`Instruction ${node.name}: expected a leading u8 discriminator; update the event collision check`);
            }
            if (argument.defaultValue.number === EVENT_CPI_TAG) {
                throw new Error(`Instruction ${node.name} conflicts with the self-CPI event prefix: tag ${EVENT_CPI_TAG} is reserved`);
            }
            return node;
        },
    }, {
        select: '[eventNode]',
        transform: node => {
            if ((node.discriminators?.length ?? 0) !== 0) {
                throw new Error(`Expected a name-derived event discriminator for ${node.name}`);
            }
            const bytes = createHash('sha256').update(`event:${pascalCase(node.name)}`).digest().subarray(0, EVENT_DISCRIMINATOR_LEN);
            const constant = constantValueNodeFromBytes('base16', bytes.toString('hex'));
            return {
                ...node,
                discriminators: [constantDiscriminatorNode(constant)],
                data: hiddenPrefixTypeNode(node.data, [{ ...constant, type: fixedSizeTypeNode(constant.type, bytes.length) }]),
            };
        },
    }]);
}
