import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createFromRoot, programNode, rootNode } from 'codama';
import eventDiscriminators from './event-discriminators.mjs';

const idl = JSON.parse(readFileSync(new URL('../idl.json', import.meta.url), 'utf8'));
const golden = JSON.parse(readFileSync(new URL('../interface/tests/fixtures/events.json', import.meta.url), 'utf8'));
const eventTag = Buffer.from(golden.Proposed, 'hex')[0];

function instructionWithTag(tag) {
    const instruction = structuredClone(idl.program.instructions[0]);
    instruction.name = 'futureInstruction';
    instruction.arguments[0].defaultValue.number = tag;
    return instruction;
}

function generate(instruction) {
    return createFromRoot(rootNode(programNode({
        name: idl.program.name,
        publicKey: idl.program.publicKey,
        instructions: [instruction],
    }))).accept(eventDiscriminators());
}

test('only the event prefix tag conflicts among all u8 instruction tags', () => {
    for (let tag = 0; tag <= 255; tag++) {
        const run = () => generate(instructionWithTag(tag));
        if (tag === eventTag) {
            assert.throws(run, /futureInstruction.*conflicts with.*event/i);
        } else {
            assert.doesNotThrow(run);
        }
    }
});

test('changing instruction discriminator format requires updating the collision check', () => {
    const instruction = instructionWithTag(0);
    instruction.arguments[0].type.format = 'u16';
    assert.throws(() => generate(instruction), /futureInstruction.*u8/i);
});
