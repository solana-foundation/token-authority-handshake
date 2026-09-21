import { AuthorityType } from '@solana-program/token-2022';
import { expect, it } from 'vitest';

import { getAuthorityTypeName } from '../src';

it('returns names for known authority types', () => {
    expect(getAuthorityTypeName({ interface: 0, rawType: AuthorityType.MintTokens })).toBe('MintTokens');
    expect(getAuthorityTypeName({ interface: 0, rawType: AuthorityType.FreezeAccount })).toBe('FreezeAccount');
    expect(getAuthorityTypeName({ interface: 0, rawType: AuthorityType.PermissionedBurn })).toBe('PermissionedBurn');
});

it('includes the raw type in the fallback name for an unknown authority', () => {
    const unknownAuthorityType = 255; // Unassigned value within the u8 wire range.
    expect(getAuthorityTypeName({ interface: 0, rawType: unknownAuthorityType })).toBe('AuthorityType 255');
});

it('names metadata and group update authorities instead of raw type 0', () => {
    expect(getAuthorityTypeName({ interface: 1, rawType: 0 })).toBe('MetadataUpdateAuthority');
    expect(getAuthorityTypeName({ interface: 2, rawType: 0 })).toBe('GroupUpdateAuthority');
});

it('includes the interface in the fallback name outside interface 0', () => {
    expect(getAuthorityTypeName({ interface: 1, rawType: 1 })).toBe('Interface 1 AuthorityType 1');
    expect(getAuthorityTypeName({ interface: 3, rawType: 0 })).toBe('Interface 3 AuthorityType 0');
});
