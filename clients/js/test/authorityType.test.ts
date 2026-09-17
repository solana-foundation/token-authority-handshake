import { AuthorityType } from '@solana-program/token-2022';
import { expect, it } from 'vitest';

import { getAuthorityTypeName } from '../src';

it('returns names for known authority types', () => {
    expect(getAuthorityTypeName(AuthorityType.MintTokens)).toBe('MintTokens');
    expect(getAuthorityTypeName(AuthorityType.FreezeAccount)).toBe('FreezeAccount');
    expect(getAuthorityTypeName(AuthorityType.PermissionedBurn)).toBe('PermissionedBurn');
});

it('includes the raw type in the fallback name for an unknown authority', () => {
    const unknownAuthorityType = 255; // Unassigned value within the u8 wire range.
    expect(getAuthorityTypeName(unknownAuthorityType)).toBe('AuthorityType 255');
});
