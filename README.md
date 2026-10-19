# Token Authority Handshake

> :warning: Reference implementation only - not audited for mainnet use. Review and audit before deploying to production.

An opt-in protocol for transferring and renouncing mint authorities on Solana.
The current holder proposes a change, the receiver acknowledges it, and the
holder executes it within an agreed window. Renouncement has no receiver and can
execute immediately or after a holder-selected delay.

Supports SPL Token and Token-2022 mint authorities, plus Token-2022 metadata and
group update authorities. The [specification](docs/spec.md) defines the complete
account, instruction and event contracts.

## What it does

Three roles take part: the **holder** controls the authority, the **receiver**
proves control of the destination, and the **rent payer** funds the proposal
record and receives its lamports back on closure. The payer may be the holder or
a separate signer.

The program records intent without taking custody of the authority. The holder
can keep using it until execution and can still change it directly through the
token program. The handshake governs changes submitted through this program.

## State

Each proposal is one 192-byte `Handshake` PDA, derived from
`[b"handshake", mint, interface_u8, raw_type_u8]`. There can be only one open
proposal for a given mint and authority type.

The record stores the mint and token program, proposer, receiver, rent payer,
transfer or renounce mode, acknowledgment, execution window and creation slot.
Acknowledge, Execute and Decline carry that slot to distinguish proposals created
in different slots. See the [record layout](docs/spec.md#3-accounts) and
[proposal-binding limits](docs/spec.md#5-authorization-model).

## Lifecycle

```text
Transfer:  Propose -> Acknowledge -> Execute -> closed
           holder    receiver       holder

Renounce:  Propose -> Execute -> closed
           holder    holder

While open:
  Cancel  -> current holder closes either mode with an authority proof
  Decline -> receiver closes a transfer, before or after acknowledgment
  Expire  -> anyone closes either mode after expiry

Every close returns all record lamports to the stored rent payer.
```

Acknowledge and Execute can share one transaction. Renounce needs no acknowledgment;
execution permanently clears the selected authority. Cancel requires the authority
to still exist and the mint to remain open. Decline and Expire do not need the mint.

## Instructions

| Instruction | Authorization | Effect |
| --- | --- | --- |
| Propose | Current holder proof and payer signature | Opens a transfer or renounce proposal. |
| Acknowledge | Receiver proof | Acknowledges an unexpired transfer. |
| Execute | Original proposer, still holding the authority | Applies the change within its window and closes the record. |
| Cancel | Current holder proof | Closes either mode without changing the authority. |
| Expire | Permissionless | Closes after expiry. |
| Decline | Receiver proof | Closes a transfer, including one already acknowledged or expired. |

Holder proofs run through the token program. Receiver proofs are checked by the
handshake. Keypairs sign directly, PDA authorities sign through their owning
program, and native multisigs supply member signatures. Detailed accounts and
errors are in the [instruction reference](docs/spec.md#6-instructions).

## Integration notes

- **Time.** Execute accepts `not_before <= now <= expires_at`; Expire requires
  `now > expires_at`. Acknowledge can precede `not_before`. Time comes from the
  cluster Clock. Proposals expire within 30 days. In either mode, `not_before = 0`
  allows immediate execution; a future timestamp adds a voluntary delay.
- **Authority support.** Interface 0 uses the mint's `SetAuthority` types, excluding
  token-account owner and close authority. Interfaces 1 and 2 update Token-2022
  metadata and group authority and require direct signers. Native multisig support
  depends on the authority and token implementation; the supported builds are
  Token-2022 v11 and p-token. Native multisig members cannot exercise
  ConfidentialTransferMint or PermissionedBurn, only move them on with `SetAuthority`.
  See [compatibility](docs/spec.md#4-forward-compatibility).
- **Proposal identity.** `created_slot` is not a unique nonce: closing and recreating
  a proposal in the same slot lets a retained Acknowledge, Execute or Decline for the
  first proposal act on the second, including a different receiver or mode.
  Cancel has no slot binding and can close a later proposal with the same payer.
  Discard retained authorizations once their proposal closes. Integrations must
  account for these [accepted limits](docs/spec.md#5-authorization-model).
- **Mint closure.** A record binds the mint address, not one mint instance. Before
  closing a mint, cancel its open proposals (Cancel needs the open mint) and discard
  retained Execute authorizations for it. Do not reuse a mint address for a new asset.
- **Current state.** Checked readers validate the owner, size and discriminator.
  Compare the fetched mint, interface, raw type and other terms with the user's
  intent and read the current holder of the exact interface/type before signing. A raw authority change can make an
  open proposal stale; clearing the authority can leave Expire as its only exit.
- **Events.** All six instructions emit self-CPI events. Use `decodeHandshakeEvent`
  on inner instruction data and require transaction `meta.err === null`.
  [Event layouts](docs/spec.md#appendix-c-events) describe how to reconstruct a proposal.

## Clients

The [TypeScript client](clients/js) provides generated Kit builders, PDA derivation,
errors and event codecs, with handwritten checked readers and helpers. The
[Rust client](clients/rust) exposes generated builders, `Handshake::from_account`
for checked reads, `Handshake::from_expected_account` to also require the intended
mint, interface and raw type, and the interface event types and decoder.

For an existing, unacknowledged transfer whose terms you have verified, with
`rpc`, `handshake` and the holder/receiver Kit signers available:

```ts
import { fetchEncodedAccount } from '@solana/kit';
import {
    fetchCheckedHandshake,
    getAcknowledgeAndExecuteInstructions,
    getHandshakeReceiverWarning,
} from '@hoodieshq/token-authority-handshake';

const { data: record } = await fetchCheckedHandshake(rpc, handshake);
const receiverAccount = await fetchEncodedAccount(rpc, record.receiver);
const warning = getHandshakeReceiverWarning(record, receiverAccount);
if (warning) console.warn(warning); // Also display in your confirmation UI before requesting signatures.
const instructions = getAcknowledgeAndExecuteInstructions({
    handshake,
    mint: record.mint,
    tokenProgram: record.tokenProgram,
    rentPayer: record.rentPayer,
    createdSlot: record.createdSlot,
    currentAuthority: holder,
    receiver,
});
// Include both instructions in one transaction, signed by both authorities and the fee payer.
```

For native multisigs, pass the authority address and its
`currentAuthorityMultisigSigners` or `receiverMultisigSigners`. Already acknowledged
transfers and Renounce proposals use `getExecuteInstruction` directly.
Use `bigint` for 64-bit slots and timestamps; decoded record fields already use it.

`getAuthorityTypeName(record)` names the interface and raw type, retaining unknown
values in a fallback label. `requiresDirectSigner(record)` flags authorities that native
multisig members cannot exercise. `getHandshakeReceiverWarning(record, receiverAccount)`
also checks the receiver address, owner and size and returns a warning to display before
signing, or `null`. A `null` result is not a transfer-validity check. Use this check before
direct Execute calls for already acknowledged transfers too.
`isHandshakeStale(record, { interface, rawType, authority })` compares the proposer with the current holder read from the mint (`null` if cleared)
and rejects a mismatched interface/type. It does not check expiry.

Use `fetchCheckedHandshake` or `decodeCheckedHandshake` for account reads; generated
readers decode bytes without checking their owner, size or discriminator. The program
and clients target the compiled program ID. Generated `programAddress` overrides do
not retarget the binary; the Acknowledge/Execute helper rejects a different address.

Generated instruction identifiers and parsers decode data only. They keep the supplied
`programAddress`, accept trailing bytes and do not prove which program an instruction
targets. Before trusting a parsed instruction, require `programAddress` to equal
`TOKEN_AUTHORITY_HANDSHAKE_PROGRAM_ADDRESS`; the program itself rejects trailing bytes.

Builders and PDA helpers reject an `interface` or `rawType` that is not an integer
from 0 to 255. `isTokenAuthorityHandshakeError` requires the expected error code, so
propagated System or Token errors at a handshake instruction do not match.

## Build and test

```sh
make build-sbf-program
make test-interface test-program test-clients-rust
make test-js-clients-js
make generate-clients
make check-bench-program
make check-all
```

Mollusk exercises the compiled program, LiteSVM checks signed client transactions,
and interface/client tests pin wire compatibility. `make check-all` runs the local
CI checks and rejects changes to generated output or the CU baseline.
The shared Solana workflow runs dependency audit, spellcheck and `no_std` checks;
project jobs prepare pinned test fixtures, verify generated clients and build the JS bundle.

`make test-program` builds the test-only PDA caller and verifies the pinned
Token-2022 v11 ELF. See [testing fixtures and compute units](docs/testing.md) for
fixture provenance, client-test setup and benchmark commands.

### Toolchain

| Tool | Version |
| --- | --- |
| Rust | 1.93.1, plus `nightly-2026-01-22` for fmt, clippy and no_std checks |
| Agave CLI | 4.2.2 |
| `cargo-build-sbf` | 4.2.0 (`cargo install cargo-build-sbf --version 4.2.0 --locked`) |
| platform-tools | v1.56, SBPF v3 |
| `codama-cli` | 0.13.2 (installed by `make generate-idl-workspace`) |
| Node / pnpm | 24 / 10.15 |

The shared checks also require `cargo-audit`, `cargo-spellcheck`, `cargo-hack` and
`rust-src` for the pinned nightly toolchain. The program's `no_std` build uses
`alloc` for CPI account forwarding; the interface is checked with core only.

## Layout

| Path | Purpose |
| --- | --- |
| `interface/` | Wire types and the source for Codama IDL generation. |
| `program/` | Pinocchio program, Mollusk tests and CU benchmarks. |
| `clients/js/` | Generated Kit client and handwritten helpers. |
| `clients/rust/` | Generated Rust client and checked account reader. |
| `idl.json` | Generated IDL; CI checks for drift. |
| `docs/spec.md` | Protocol specification. |

## Status and security

Development program ID: `Hand3LGrqv2roffBHvNSN6KEoiM43PaoQtSgyZSPJn5X`.
The program has been through a Cantina [Apex](https://www.cantina.security/apex)
AI audit scan, not a full external audit, and should be audited before it is
used in production. The recommended release sequence for a production deployment
is devnet, external audit, mainnet, then removal of the upgrade authority. This
repository does not establish an immutable production deployment.

Report vulnerabilities through the [security policy](SECURITY.md).
