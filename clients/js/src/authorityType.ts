import { type Handshake } from './generated';

// SPL Token-2022 AuthorityType wire values, matching @solana-program/token-2022.
// Knowing a name does not imply that the type is supported by this mint or handshake.
export const AUTHORITY_TYPE_NAMES = [
    'MintTokens',
    'FreezeAccount',
    'AccountOwner',
    'CloseAccount',
    'TransferFeeConfig',
    'WithheldWithdraw',
    'CloseMint',
    'InterestRate',
    'PermanentDelegate',
    'ConfidentialTransferMint',
    'TransferHookProgramId',
    'ConfidentialTransferFeeConfig',
    'MetadataPointer',
    'GroupPointer',
    'GroupMemberPointer',
    'ScaledUiAmount',
    'Pause',
    'PermissionedBurn',
] as const;

// Interfaces 1 and 2 update the single authority of the mint's metadata or group, with rawType 0.
const UPDATE_AUTHORITY_NAMES: Record<number, string> = { 1: 'MetadataUpdateAuthority', 2: 'GroupUpdateAuthority' };

/** Names the authority a record or proposal targets, including unknown future wire values. */
export function getAuthorityTypeName(target: Pick<Handshake, 'interface' | 'rawType'>): string {
    const { interface: iface, rawType } = target;
    if (iface === 0) return AUTHORITY_TYPE_NAMES[rawType] ?? `AuthorityType ${rawType}`;
    return (rawType === 0 ? UPDATE_AUTHORITY_NAMES[iface] : undefined) ?? `Interface ${iface} AuthorityType ${rawType}`;
}
