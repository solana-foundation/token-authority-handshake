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

/** Names interface 0 (SetAuthority) types, including unknown future wire values. */
export function getAuthorityTypeName(rawType: number): string {
    return AUTHORITY_TYPE_NAMES[rawType] ?? `AuthorityType ${rawType}`;
}
