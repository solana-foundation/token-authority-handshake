import { describe, expect, it } from 'vitest';

import { AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS } from '../src';

describe('generated client', () => {
    it('exports the program address', () => {
        expect(AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS).toBe('Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X');
    });
});
