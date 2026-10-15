# Token Authority Handshake: Program Specification

Last updated: 2026-09-25.

## 1. Purpose

The program turns Token-2022's one-step `SetAuthority` into a handshake: the current holder proposes a change on-chain, the receiver acknowledges it by proving control of the destination, and the holder executes it inside an agreed window. A mistyped destination cannot be acknowledged by anyone who does not control it, so the proposal expires. Renouncing an authority (`None`) becomes a proposal with an optional execution delay that can be cancelled until executed. The authority stays with its holder and remains usable until Execute applies the change.

## 2. Principle

The program records intent. A Transfer requires receiver acknowledgment and a final holder authorization; Renounce requires a final holder authorization and allows an optional execution delay. It never takes custody of an authority and never signs as one. It signs with PDAs only to create its record account and authenticate event self-CPIs. No pass-through execution, no roles, no configuration, no admin.

The deployment plan is to make the program immutable after audit by removing its upgrade authority. Subsequent program versions would use a new program ID. Records are transient; no migration mechanism is defined.

## 3. Accounts

The only account type is `Handshake`.

```
seeds = ["handshake", mint, interface: u8, raw_type: u8]
```

One record per `(mint, interface, raw_type)`: a second concurrent proposal for the same authority fails on account creation.

```rust
struct Handshake {
    discriminator: u8,     // always 1
    bump: u8,
    interface: u8,         // 0 SetAuthority / 1 metadata / 2 group
    raw_type: u8,          // interface 0: AuthorityType, forwarded verbatim; 0 otherwise
    mode: u8,              // 0 = Transfer, 1 = Renounce
    acknowledged: u8,      // 0 / 1; Transfer only
    padding: [u8; 2],      // zero
    mint: Pubkey,
    token_program: Pubkey, // mint.owner at Propose; checked at Execute / Cancel
    proposer: Pubkey,      // holder at Propose; must equal the holder at Execute
    receiver: Pubkey,      // Pubkey::default() for Renounce
    rent_payer: Pubkey,    // receives lamports on close
    not_before: i64,       // earliest Execute; 0 = none
    expires_at: i64,       // last time for Acknowledge / Execute; cleanup remains possible
    created_slot: u64,     // Clock::slot at Propose; binds Acknowledge / Execute / Decline to this proposal
}
```

Layout: 192 bytes, `#[repr(C)]`, alignment 1, no version byte (new versions get a new program ID). Integers are little-endian.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | `discriminator` |
| 1 | 1 | `bump` |
| 2 | 1 | `interface` |
| 3 | 1 | `raw_type` |
| 4 | 1 | `mode` |
| 5 | 1 | `acknowledged` |
| 6 | 2 | `padding` |
| 8 | 32 | `mint` |
| 40 | 32 | `token_program` |
| 72 | 32 | `proposer` |
| 104 | 32 | `receiver` |
| 136 | 32 | `rent_payer` |
| 168 | 8 | `not_before` |
| 176 | 8 | `expires_at` |
| 184 | 8 | `created_slot` |

The layout is frozen by the IDL and by golden-byte tests in the interface crate.

Events use a separate PDA derived from `[b"__event_authority"]` and the program ID with the canonical bump. This address requires no account data, allocation or rent funding; it authenticates event self-CPIs only (appendix C).

## 4. Forward compatibility

The program does not know what an authority means, only how it is changed. `interface` selects the CPI branch; for interface 0, `raw_type` is forwarded into the `SetAuthority` instruction data verbatim, and the token program validates the value.

The workflow relies on one contract of `SetAuthority`: an authority of a given type is changed by its current holder. Propose creates the record and then issues a no-op authority update for the specific `(interface, raw_type)`; a failed proof rolls back record creation. A future type can use the existing interface only if it preserves the authority-update encoding, account requirements and holder authorization semantics. Propose does not establish those properties for future implementations. Types with a non-standard signer model, and extensions with their own authority-update instruction, require a new program ID. Type names live in the client; an unknown `raw_type` renders as `AuthorityType N`, and the client should warn that the type is not on its known list.

Residual risk, stated: Propose proves that the current holder signs for a given type; it does not prove that a no-op update of a future type has no side effects. Accepted for the immutable program.

| interface | raw_type | CPI |
| --- | --- | --- |
| 0 | any `AuthorityType` (MintTokens, FreezeAccount, CloseMint, TransferFeeConfig, WithheldWithdraw, InterestRate, PermanentDelegate, ConfidentialTransferMint, ConfidentialTransferFeeConfig, TransferHookProgramId, MetadataPointer, GroupPointer, GroupMemberPointer, ScaledUiAmount, Pause, PermissionedBurn, future variants) except AccountOwner (2) and CloseAccount (3) | `SetAuthority` of the mint's token program, `raw_type` verbatim |
| 1 | 0 (enforced) | `UpdateAuthority` from spl-token-metadata-interface (embedded TokenMetadata) |
| 2 | 0 (enforced) | `UpdateGroupAuthority` from spl-token-group-interface (TokenGroup) |

Interfaces 1 and 2: `UpdateAuthority` and `UpdateGroupAuthority` require a direct signer and do not support native multisig. The members of a native multisig cannot exercise these authorities; only the multisig account's own key could. Acknowledge and Decline therefore reject a native multisig receiver for interfaces 1 and 2. The check applies when the receiver acts: a receiver that acknowledges as a wallet and then initializes a multisig at its own address defeats it at its own cost. The holder for these interfaces is by construction a direct signer (keypair or PDA via CPI). Interfaces 1 and 2 require `mint.owner == Token-2022`, checked by the program.

Legacy SPL Token. Mints owned by the SPL Token program are supported through interface 0 with MintTokens and FreezeAccount; the `SetAuthority` layout is identical. Other mint-level `raw_type` values are rejected by the token program at Propose. The `token_program` account must equal `mint.owner`.

Native multisig and token programs. The supported token implementations classify an account as a native multisig when it is 355 bytes long and owned by *either* SPL Token or Token-2022 (`validate_owner` in Token-2022 and in p-token). A multisig created under one program can therefore hold and receive authorities of mints on the other. The program mirrors this classification (section 5). Supported builds are Token-2022 v11 and p-token.

Direct-signer authorities under interface 0. Native multisig receivers are accepted even for authorities exercised by direct-signer instructions: ConfidentialTransferMint (`UpdateMint`, `ApproveAccount`) and PermissionedBurn (the permissioned `Burn`) in Token-2022 v11. Their members cannot use these instructions but can move the authority on with `SetAuthority`. Clients should warn before a native multisig receives such an authority; the TypeScript client exposes `getHandshakeReceiverWarning(record, receiverAccount)` for this check and `requiresDirectSigner` for the authority type alone. A PDA authority signs directly through CPI and is not affected.

Out of scope: AccountOwner and CloseAccount (token-account level; rejected by the program, see Propose step 1); Metaplex metadata; the confidential transfer auditor ElGamal key (a parameter, not an authority: it is changed via `UpdateMint` by the ConfidentialTransferMint authority, which is itself covered).

## 5. Authorization model

**Holder (Propose, Execute, Cancel).** The program binds the supplied accounts to the record, but delegates proof of the holder's authority to an authority-update CPI. For interface 0, the token program's `validate_owner` checks keypairs (`is_signer` and key equality), native multisigs (m-of-n member signatures from `remaining`), or PDAs of another program (signer via CPI). Interfaces 1 and 2 require a direct signer and key equality. At Propose and Cancel the CPI is a no-op update (current → current), which preserves the selected authority and fails if the caller is not its current holder. At Execute the CPI is the real change. In every case the holder account and `remaining` are passed through unchanged, with their incoming signer and writable flags.

**Receiver (Acknowledge, Decline).** The receiver holds nothing on the mint yet, so the token program cannot be used. The program checks control directly, mirroring `validate_owner`:

- If `receiver.data_len() == Multisig::LEN` (355) and `receiver.owner` is SPL Token or Token-2022: the receiver is a native multisig. Parse `m`, `n`, `is_initialized`, `signers[..n]`; require `is_initialized` and `1 ≤ m ≤ n ≤ 11`. For every account in `remaining`, for every position in `signers[..n]` that is not yet matched and whose key equals the account: require the account to be a signer (a member present without `is_signer` is an error), mark the position matched, increment the count. Require count ≥ m. Each position is matched at most once; a key that appears in several positions counts once per position, exactly as in the token program. Reject a native multisig receiver for interfaces 1 and 2.
- Otherwise: require `receiver.is_signer`. A keypair signs directly; a PDA signs via CPI from its program.

Receiver proof authorizes the receiver-side business actions; proof of the holder's authority is delegated to the token program. The internal event handler separately authenticates the event-authority PDA signature (appendix C).

**Proposal binding.** Acknowledge, Execute and Decline carry `created_slot: u64` and require `created_slot == handshake.created_slot`. The record address is the same for every change of a given authority, so an authorization prepared for one proposal (for example a Squads vault transaction approved but not yet executed) would otherwise remain executable against a later proposal at the same address. Slot rather than timestamp: the value comes from the Clock sysvar, not from instruction data. Cancel does not carry `created_slot`: it moves nothing and returns rent to the recorded payer, so a stale Cancel cannot move an authority or redirect rent, and a kill switch should not depend on reading `created_slot` first (the holder supplies the stored `rent_payer`, which can be a separate signer). A stale Cancel can still close a later proposal that uses the same `rent_payer` (a different payer fails with `RentPayerMismatch`); a threshold holder that leaves an approved Cancel unexecuted should discard it or change the payer. Decline carries `created_slot` so a delayed receiver refusal cannot close a later proposal to the same receiver. Known limit: Propose → close → Propose within one slot yields the same `created_slot`; both proposals require the holder's own (threshold) actions inside one slot and this limit is accepted. The terms of the second proposal are unconstrained: a receiver authorization prepared for the first applies to the second even with a different `not_before` and `expires_at`, and a retained holder Execute for the first executes the second with its own receiver and mode, including a Renounce. Approving the second Propose is not approval to execute it. Holders and receivers should discard authorizations whose proposal has closed, and read the record when they execute an authorization, not only when they approve it.

**Mint address reuse.** The record binds the mint address, not one mint instance. Neither the runtime nor the mint account carries a creation marker, and the program is not notified when a mint closes, so a record can outlive its mint. If a Token-2022 mint is closed and recreated at the same address with the old proposer as authority, a retained Execute applies to the new mint. Whoever recreates the mint already chooses every authority at initialization, so this grants no control it could not set directly. Before closing a mint, cancel its open proposals (Cancel needs the open mint) and discard retained Execute authorizations for it; do not reuse a mint address for a new asset.

## 6. Instructions

All six business instructions include `event_authority` and `self_program` after the existing named accounts and before any remaining multisig signers. Both are readonly and require no caller signature; writable privilege promotion from transaction account merging is accepted. Builders supply their addresses automatically. These two accounts are parsed separately and the program does not add them to Token or System CPIs. A caller can still list either address among the remaining accounts forwarded to Token; they retain their incoming privileges, but the program never signs for them in that CPI. Existing callers must supply them; instruction data and the Handshake layout are unchanged.

Each successful instruction emits its matching event as the final action, after all business mutations and any closure/refund. Event validation or emission failure fails the instruction and rolls back the transaction. A business instruction needs one free level of CPI depth for its event self-CPI. Integrating programs must leave room for both the handshake invocation and its nested CPIs. See appendix C for payloads and authentication.

### Propose { interface, raw_type, receiver: Option<Pubkey>, not_before, expires_at }

Accounts: `current_authority` · `payer` (signer, writable) · `mint` (writable) · `handshake` (writable, PDA) · `token_program` · `system_program` · `event_authority` · `self_program` · remaining: holder's multisig signers.

1. `mint.owner` must be one of the two constant program IDs (Token-2022, SPL Token) and `token_program.key == mint.owner`. `mint` must unpack as an initialized Mint (base 82 bytes, or an extension account with account type = Mint); a token account or multisig account is rejected. `interface ∈ {0, 1, 2}`. For `interface == 0`: `raw_type ∉ {2, 3}` (AccountOwner, CloseAccount). For `interface ≠ 0`: `raw_type == 0` and `mint.owner == Token-2022`.
2. `expires_at ∈ (now, now + MAX_WINDOW]`.
3. `receiver == None` → `mode = Renounce`. Otherwise `mode = Transfer`. Both modes require `not_before == 0` or `now ≤ not_before`. `receiver == Some(Pubkey::default())` is rejected (it would be a disguised Renounce; for interfaces 1 and 2 the zero pubkey encodes `None`), and so is `receiver == current_authority.key` (a self-transfer does not change the authority). Both fail with `InvalidReceiver`.
4. Require `not_before < expires_at`.
5. Create the record: `proposer = current_authority.key`, `receiver`, `rent_payer = payer.key`, `acknowledged = 0`, timestamps, `created_slot = Clock::slot`. If the PDA already holds lamports (prefunded by a third party), transfer the shortfall to rent exemption from `payer`, then `allocate` and `assign` the account with the PDA signature, instead of `create_account`; otherwise anyone could block Propose for a given authority by sending one lamport to its derivable address. Prefunded lamports go to `rent_payer` on close, not their sender. The named `system_program` account is not checked; System CPIs target its constant ID and rely on the runtime to resolve that program.
6. Holder proof: no-op CPI per the dispatch table, current → current, with `current_authority` and `remaining` passed through. The authority does not move.

### Acknowledge { created_slot }

Accounts: `receiver` · `handshake` (writable) · `event_authority` · `self_program` · remaining: receiver's multisig signers.

`mode == Transfer` · `created_slot` matches · `receiver.key == handshake.receiver` · `acknowledged == 0` · `now ≤ expires_at` · receiver proof per the authorization model → set `acknowledged = 1`.

May be executed any time before expiry, independently of the holder, and may be placed in the same transaction as Execute when both parties are present.

### Decline { created_slot }

Accounts: `receiver` · `handshake` (writable) · `rent_payer` (writable) · `event_authority` · `self_program` · remaining: receiver's multisig signers.

`mode == Transfer` · `created_slot` matches · `receiver.key == handshake.receiver` · `rent_payer.key == handshake.rent_payer` · receiver proof per the authorization model → close the record, all lamports → `rent_payer`.

The receiver may decline a pending or acknowledged transfer at any time before the record is closed, including before `not_before` or after `expires_at`. Renounce has no receiver and cannot be declined. No holder signature, mint account or token CPI is required; a changed authority or a closed mint does not prevent Decline.

Decline does not change any mint authority. It closes the record rather than storing a declined flag; clients identify a decline from the `Declined` event in a successful transaction. Once closed, the holder may create a new proposal at the same PDA. An Execute that completes first leaves no record to decline; a Decline that completes first leaves no record to execute.

### Execute { created_slot }

Accounts: `current_authority` · `mint` (writable) · `handshake` (writable) · `rent_payer` (writable) · `token_program` · `event_authority` · `self_program` · remaining: holder's multisig signers.

`created_slot` matches · `mint.key == handshake.mint` · `token_program.key == handshake.token_program` · `current_authority.key == handshake.proposer` · `rent_payer.key == handshake.rent_payer` · `not_before ≤ now ≤ expires_at`.

- Transfer: require `acknowledged == 1` → CPI per the dispatch table, current → receiver, with `current_authority` and `remaining` passed through.
- Renounce → CPI per the dispatch table, current → `None`.

Close the record, lamports → `rent_payer`.

### Cancel

No instruction data.

Accounts: `current_authority` · `mint` (writable) · `handshake` (writable) · `rent_payer` (writable) · `token_program` · `event_authority` · `self_program` · remaining: holder's multisig signers.

`mint.key == handshake.mint` · `token_program.key == handshake.token_program` · `rent_payer.key == handshake.rent_payer` · any time before close · holder proof: no-op CPI current → current → close the record, lamports → `rent_payer`.

The canceller is whoever currently holds the authority, not necessarily `proposer`: if the authority has been moved by a raw `SetAuthority`, the new holder must be able to clear a stale record on its authority.

### Expire

Accounts: `handshake` (writable) · `rent_payer` (writable) · `event_authority` · `self_program`. No caller signature required.

`now > expires_at` · `rent_payer.key == handshake.rent_payer` → close the record, lamports → `rent_payer`.

On every close path the `rent_payer` account must match the one stored in the record; permissionless Expire does not choose where lamports go.

Six business instructions, an internal event handler, and one function that builds an authority-update CPI from `(interface, raw_type, current, new_authority)`. Acknowledge and Execute can share a transaction. Propose can share one with Acknowledge, Execute or Decline when the later instruction supplies the matching slot. An off-chain sender can predict the landing slot; a CPI caller can read the Clock during execution. A wrong `created_slot` fails the transaction with `ProposalMismatch`. The program enforces no minimum pending time for either Transfer or Renounce.

Closed mint: if the mint is closed (CloseMint) while a record is open, Cancel cannot succeed (the no-op CPI has no mint to act on); the receiver can still clear a Transfer record with Decline, or anyone can use Expire after `expires_at`. Neither Decline nor Expire takes a mint account. The same holds when the authority is cleared by a raw `SetAuthority` to `None` while a record is open: Cancel and Execute fail in the token program, and a Renounce record then resolves only through Expire.

Record validation on every instruction after Propose: the record must be owned by the program, be exactly 192 bytes and carry discriminator 1. For the base mint and freeze authorities, Renounce clears the four-byte `COption` tag in account data; the unused pubkey bytes are not part of the absent value. The pinned fixtures differ in whether those bytes are cleared. Other authority fields use their own optional-key representation; clients must decode the field rather than inspect stale key bytes.

## 7. Token program behavior the program relies on

- `SetAuthority`: accounts `[mint, authority, ...multisig_signers]`, data `[6, authority_type: u8, option_tag: u8, new_authority?: Pubkey]`, where tag 0 omits the key and tag 1 includes its 32 bytes. This instruction encoding differs from the four-byte `COption` tag in base Mint account data.
- In every mint branch of `process_set_authority` the signature is validated against the current holder of that authority type (`validate_owner`), including PermanentDelegate, where the current delegate signs. The holder authorizes the update directly or through a supported multisig proof. This is a compatibility requirement for the supported token implementations, not a guarantee about future authority types.
- A cleared authority cannot be restored: `SetAuthority` on a type that is `None` fails (`FixedSupply`, `MintCannotFreeze`, `AuthorityTypeNotSupported`). This is what makes Renounce irreversible.
- `SetAuthority` does not compare `new_authority` with the current value; a no-op update succeeds. Used by the holder proof in Propose and Cancel. Verified for all mint branches. `process_set_authority` tries to unpack the account as a token Account before Mint; the program therefore checks the Mint type itself (Propose step 1).
- `validate_owner` for a non-multisig authority checks `is_signer` and key equality; a PDA signing via `invoke_signed` passes. For a multisig it requires an account of `Multisig::LEN` owned by SPL Token or Token-2022 and counts member signatures among the remaining accounts by position, requiring at least `m`.
- Multisig layout (355 bytes): `m: u8`, `n: u8`, `is_initialized: u8`, `signers: [Pubkey; 11]`. Members are `signers[..n]`.
- Interfaces 1 and 2 (`UpdateAuthority` in the token-metadata processor, `UpdateGroupAuthority` in the token-group processor): accounts `[mint, update_authority]`; the metadata / group account is the mint itself. `check_update_authority` requires `update_authority.is_signer` and key equality; no multisig support. A cleared update authority is final (`ImmutableMetadata`, `ImmutableGroup`). Neither processor compares `new_authority` with the current value, so a no-op update succeeds; confirmed against the Token-2022 v11.0.0 ELF by `metadata_and_group_real_cpi_lifecycle`. `new_authority` is encoded as `OptionalNonZeroPubkey` (`None` = zero pubkey), rather than the one-byte option tag and optional key used by `SetAuthority`. Discriminators: `update_the_authority` = `[215, 228, 166, 228, 84, 100, 86, 123]`, `spl_token_group_interface:update_authority` = `[161, 105, 88, 1, 237, 221, 216, 203]`.
- The supported legacy-address implementation is p-token, with the same `SetAuthority` encoding and cross-program multisig classification described above. Its mint authority types are MintTokens and FreezeAccount only. A program address alone does not identify the deployed implementation; deployment checks must establish compatibility with this contract.

Compatibility contract: the items above are behavior of an upgradeable program that an immutable program depends on. We ask SF / Anza to acknowledge them as a contract (ideally a no-op `SetAuthority` test in the token-2022 repository).

## 8. Security invariants

1. The program never holds an authority and never signs as one. Its PDA signatures are limited to creating the `Handshake` account and authenticating event self-CPIs.
2. Every authority change executed through the program is signed by the current holder, as enforced by the token program.
3. A record can only be created by the actual current holder (proof at Propose). This holds at creation: after a raw `SetAuthority` the record stays open with `proposer ≠ current holder` until the new holder cancels it, the receiver declines the transfer, or it expires; clients must compare `proposer` with the mint's current holder and show such records as stale.
4. A transfer executes only to a receiver that has proven control of the destination (Acknowledge). A mistyped receiver cannot be acknowledged by anyone who does not control it.
5. One record per `(mint, interface, raw_type)`; a repeated Propose fails on account creation. For interfaces 1 and 2 this depends on `raw_type == 0` being enforced.
6. Acknowledge, Execute and Decline are bound to a specific proposal via `created_slot`; an authorization prepared for an earlier proposal cannot act on a later one (same-slot re-creation excepted, section 5).
7. Every record is resolvable without trusting anyone: the current holder via Cancel while the authority exists and the mint is open; the proven receiver of a Transfer via Decline at any time before close, whether acknowledged or not; anyone via Expire after `expires_at`. Every close returns all record lamports to its stored `rent_payer`.
8. Only Execute in Renounce mode clears an authority through this program, within the chosen execution window and with a holder proof. A cleared authority cannot be restored by the supported token implementation.
9. The token program IDs are constants (Token-2022, SPL Token); a mint owned by any other program is rejected, and every authority-update CPI targets the mint's own program. Time comes only from the Clock sysvar.
10. The program binds holder-side accounts to the recorded terms and delegates proof of the holder's authority to the token program. Receiver proof at Acknowledge and Decline is checked by the handshake. Event-authority signature verification authenticates only the internal event handler.
11. Enforcement is opt-in: the holder retains raw `SetAuthority`. The program guarantees the behavior of changes executed through it and the integrity of its records, not that the holder uses it.
12. The event-authority PDA signs only event self-CPIs with itself as the sole readonly account. The program never adds it to Token or System CPIs and never signs for it there. The internal handler has no state-changing behavior. Every successful business instruction emits exactly one event; an emission failure cannot leave committed business changes.

## 9. Client

A thin TypeScript client generated from the IDL: builders for the six instructions, record address derivation, `Handshake` account decoder with a checked reader that enforces the program's own record validation (owner, 192 bytes, discriminator 1), `(interface, raw_type)` → name mapping with the `AuthorityType N` fallback, a helper that returns Acknowledge + Execute instructions for composition into one transaction, a stale check (record `proposer` against the mint's current holder of that type) and decoded program errors (appendix B).

Instruction builders supply the two event accounts using compiled public-key defaults verified against canonical PDA derivation; event decoders validate the program ID, full envelope, known discriminator and exact length (appendix C). Event payloads have one schema in the interface crate: JS uses generated payload codecs with an envelope/length-checking wrapper, and the Rust client re-exports the interface event types and decoder. Check the event prefix before calling a generated business-instruction identifier. Generated instruction identifiers and parsers decode data only: they keep the supplied program address, accept trailing bytes and prove nothing about provenance, so consumers must require the canonical program ID before trusting a parsed instruction. Builders and record address derivation reject an `interface` or `raw_type` outside the integers 0..255, and the program error predicate requires an explicit error code. The Rust client adds `Handshake::from_expected_account`, which also requires the caller's intended mint, interface and raw type. Decoding bytes does not prove transaction success; consumers must check transaction metadata. Integrations (Mosaic, Explorer, SDP) are built on top of the client separately.

## 10. Stack and deployment

Pinocchio 0.11.2 `no_std`, an `interface` crate (wire types, `no_std`) and a `program` crate, Codama IDL generated from the interface crate, generated clients in `clients/js` (Kit) and `clients/rust`, Mollusk for program semantics, LiteSVM for transactional scenarios. Criteria: minimal binary and audit surface, generated clients.

Deployment: devnet → audit → mainnet → burn upgrade authority.

## 11. Open questions

Kept in sync with the proposal.

1. Proposal lifetime. `MAX_WINDOW` (30 days) is a program constant. Two governance rounds on the holder side plus one on the receiver side fit in 30 days; if SF wants longer, change the constant before deploy.
2. Program ID and audit. Whose program ID hosts the deployment and who runs the audit. Preference: a Solana Foundation program ID, immutable after audit.

## Appendix A. Instruction encoding

Business instruction data is a one-byte tag followed by the fields in order; integers are little-endian, `Option<Pubkey>` is a one-byte tag (0 = `None`, 1 = `Some`) followed by the 32-byte key when present. Trailing bytes are rejected.

| Tag | Instruction | Fields | Length |
| --- | --- | --- | --- |
| 0 | Propose | `interface: u8`, `raw_type: u8`, `receiver: Option<Pubkey>`, `not_before: i64`, `expires_at: i64` | 20 or 52 |
| 1 | Acknowledge | `created_slot: u64` | 9 |
| 2 | Execute | `created_slot: u64` | 9 |
| 3 | Cancel | none | 1 |
| 4 | Expire | none | 1 |
| 5 | Decline | `created_slot: u64` | 9 |

The internal event instruction starts with a fixed marker that distinguishes event emission from business instructions, followed by an identifier of the event type and its fields (appendix C). The dispatcher recognizes the marker before business instruction decoding and validates it in full. This internal path is not a variant of the one-byte-tagged business enum and has no public instruction builder or IDL instruction entry.

## Appendix B. Error codes

Custom program errors use codes 6000–6019, returned as `ProgramError::Custom(code)`, to avoid overlap with the current System and Token program errors. CPI errors propagate unchanged.

| Code | Name | Raised by |
| --- | --- | --- |
| 6000 | `InvalidInterface` | Propose: `interface ∉ {0, 1, 2}`, or `raw_type ≠ 0` for interfaces 1 and 2 |
| 6001 | `UnsupportedAuthorityType` | Propose: `raw_type` 2 or 3 for interface 0 |
| 6002 | `InvalidTokenProgram` | Propose: mint owner not a token program, or `token_program ≠ mint.owner`, or interfaces 1 and 2 on a legacy mint; Execute, Cancel: `token_program ≠ handshake.token_program` |
| 6003 | `InvalidMint` | Propose: account does not unpack as an initialized Mint |
| 6004 | `InvalidReceiver` | Propose: zero receiver or receiver equal to the current holder |
| 6005 | `InvalidWindow` | Propose: `expires_at` outside `(now, now + MAX_WINDOW]`, `not_before ≥ expires_at`, or nonzero `not_before` in the past |
| 6006 | Reserved | Removed; remaining error codes retain their values |
| 6007 | `InvalidHandshakeAccount` | Propose: `handshake` is not the PDA; later: wrong size or discriminator, or `mint ≠ handshake.mint` |
| 6008 | `ProposalMismatch` | Acknowledge, Execute, Decline: `created_slot` mismatch |
| 6009 | `NotTransfer` | Acknowledge or Decline on a renounce |
| 6010 | `AlreadyAcknowledged` | Acknowledge twice |
| 6011 | `NotAcknowledged` | Execute a transfer that was not acknowledged |
| 6012 | `Expired` | Acknowledge, Execute: `now > expires_at` |
| 6013 | `NotExpired` | Expire: `now ≤ expires_at` |
| 6014 | `TooEarly` | Execute: `now < not_before` |
| 6015 | `ProposerMismatch` | Execute: `current_authority ≠ handshake.proposer` |
| 6016 | `RentPayerMismatch` | Execute, Cancel, Expire, Decline: `rent_payer ≠ handshake.rent_payer` |
| 6017 | `ReceiverMismatch` | Acknowledge, Decline: `receiver ≠ handshake.receiver` |
| 6018 | `InvalidMultisig` | Acknowledge, Decline: multisig not initialized, `m`/`n` out of range, or multisig receiver for interfaces 1 and 2 |
| 6019 | `ProposalExists` | Propose: the handshake PDA already has nonempty account data |

Standard errors: `MissingRequiredSignature` (payer at Propose; receiver or missing multisig member signatures at Acknowledge / Decline), `IllegalOwner` (record not owned by the program), `NotEnoughAccountKeys`, `InvalidInstructionData`. Errors of the token program's authority-update CPI (for example `OwnerMismatch`) propagate unchanged.

Event transport uses standard errors: `IncorrectProgramId` for runtime or self-program mismatch, `InvalidSeeds` for a wrong event-authority address, `MissingRequiredSignature` for an unsigned event authority, `InvalidInstructionData` for a malformed envelope, `NotEnoughAccountKeys` for missing accounts, and `InvalidArgument` for extra accounts on the internal handler. Underlying borrow and CPI errors propagate unchanged. No additional custom error codes are allocated.

## Appendix C. Events

Each successful Propose, Acknowledge, Execute, Cancel, Expire or Decline emits one authenticated self-CPI with the corresponding event below. Events are read from inner instruction data. The envelope is:

```text
event CPI prefix [8] | event discriminator [8] | payload
```

The format follows Anchor's `emit_cpi!` convention so consumers can reuse its event decoding conventions with our schemas. No Anchor dependency is required.

The prefix marks an event-emission instruction and is shared by all event types. Its value is Anchor's [`EVENT_IX_TAG_LE`](https://docs.rs/anchor-lang/0.32.1/src/anchor_lang/event.rs.html): `e4 45 a5 2e 51 cb 9a 1d`. The following discriminator identifies the specific event: the first eight bytes of `sha256("event:<Name>")`, using the exact case-sensitive names in the table. There is no additional enum tag, length, padding or version byte. A breaking payload change gets a new name and discriminator.

Every payload starts with this 74-byte context, in order:

```text
handshake: Pubkey | created_slot: u64 | mint: Pubkey | interface: u8 | raw_type: u8
```

All integers are little-endian; public keys are 32 raw bytes. Additional fields below follow the context in the listed order; fields without an explicit type are `Pubkey`. Sizes include the 16-byte envelope.

| Event | Additional fields, in wire order | Bytes |
| --- | --- | ---: |
| `Proposed` | `token_program`, `proposer`, `receiver`, `rent_payer`, `mode: u8`, `not_before: i64`, `expires_at: i64` | 235 |
| `Acknowledged` | `receiver` | 122 |
| `Executed` | `previous_authority`, `receiver`, `mode: u8`, `rent_payer` | 187 |
| `Cancelled` | `cancelled_by`, `rent_payer` | 154 |
| `Expired` | `rent_payer` | 122 |
| `Declined` | `receiver`, `rent_payer` | 154 |

Fields come from verified instruction accounts and record state, copied before closure. `mode` matches the record: Transfer = 0, Renounce = 1; a zero `receiver` in Renounce means no new authority. `previous_authority` is the holder at Execute. `cancelled_by` is the actual current holder at Cancel, which may differ from the original proposer. `Expired` records a successful Expire instruction, not the passage of time.

Emission validates the event-authority PDA and `self_program` against the compiled program ID. The self-CPI passes only the readonly event authority, signed with its seeds and canonical bump. The handler requires exactly this PDA as signer, the full prefix and at least 16 data bytes; it does not parse event fields or change state. All emission errors propagate.

Consumers accept events only from this program in transactions with `meta.err == null`. Reconstruct full proposal terms by matching lifecycle events to `Proposed` in execution order; closing events alone omit some terms.
