import { type MaybeEncodedAccount } from '@solana/kit';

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

// Interface 0 types whose Token-2022 v11 operations check the authority's own signature:
// ConfidentialTransferMint (UpdateMint, ApproveAccount) and PermissionedBurn (permissioned burn).
const DIRECT_SIGNER_RAW_TYPES: ReadonlySet<number> = new Set([9, 17]);

/**
 * Whether the authority's operations need its own signature, so native multisig members
 * cannot exercise it. Warn before a native multisig receives such an authority; under
 * interface 0 its members can still move it on with SetAuthority. Unknown types return false.
 */
export function requiresDirectSigner(target: Pick<Handshake, 'interface' | 'rawType'>): boolean {
    if (target.interface === 0) return DIRECT_SIGNER_RAW_TYPES.has(target.rawType);
    return target.interface === 1 || target.interface === 2;
}

/**
 * Warning to display before signing a transfer to a native multisig. Pass the checked
 * record and freshly fetched receiver account. Classification mirrors the program's
 * owner/size check; a null warning does not prove the receiver or transfer is valid.
 */
export function getHandshakeReceiverWarning(
    record: Pick<Handshake, 'interface' | 'rawType' | 'receiver'>,
    receiver: MaybeEncodedAccount,
): string | null {
    if (receiver.address !== record.receiver) throw new Error('Receiver does not match the record');
    if (!receiver.exists || !requiresDirectSigner(record)) return null;
    const isNativeMultisig =
        receiver.data.length === 355 &&
        (receiver.programAddress === 'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA' ||
            receiver.programAddress === 'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb');
    if (!isNativeMultisig) return null;
    return (
        `Native multisig members cannot exercise ${getAuthorityTypeName(record)}. ` +
        (record.interface === 0 ? 'They can rotate this authority using SetAuthority. ' : '') +
        'Choose a direct signer or a PDA that signs through CPI to exercise it.'
    );
}

/** Names the authority a record or proposal targets, including unknown future wire values. */
export function getAuthorityTypeName(target: Pick<Handshake, 'interface' | 'rawType'>): string {
    const { interface: iface, rawType } = target;
    if (iface === 0) return AUTHORITY_TYPE_NAMES[rawType] ?? `AuthorityType ${rawType}`;
    return (rawType === 0 ? UPDATE_AUTHORITY_NAMES[iface] : undefined) ?? `Interface ${iface} AuthorityType ${rawType}`;
}
