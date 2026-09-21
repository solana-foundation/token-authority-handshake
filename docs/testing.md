# Testing fixtures and compute units

We keep Mollusk at `0.15.1` and load the official
[Token-2022 v11.0.0 ELF](https://github.com/solana-program/token-2022/releases/tag/program%40v11.0.0)
separately. Mollusk's bundled Token-2022 binary matches v10.0.0, apart from trailing
zero padding. It rejects a Token-2022 mint whose authority is a native multisig
owned by legacy SPL Token, returning `MissingRequiredSignature` even when enough
members sign. The same test passes with v11.0.0, which supports multisigs owned by
either token program as required by our specification.

Loading the v11 ELF preserves the pinned Mollusk dependency set. Its version and SHA-256
are pinned in the Makefile for reproducible tests; legacy SPL Token still uses
Mollusk's bundled ELF.

We can remove the separate download once a compatible Mollusk release bundles a
Token-2022 binary that passes these cross-program multisig tests and the rest of
the program suite.

## Running tests

From the repository root, `make test-program` builds the handshake and test-only
PDA caller, verifies the Token-2022 fixture and runs Mollusk tests.
`make test-js-clients-js` builds the JS client and prepares the ELFs for signed
LiteSVM transaction tests. Inside `clients/js`, `pnpm test` reuses those artifacts.

## Compute units

Run `make bench-program` to update the [CU baseline](../program/benches/compute_units.md)
and review its diff. `make check-bench-program` compares measurements without
rewriting it. Both commands build the SBF program and verify the pinned Token-2022
ELF; CI rejects changed values or scenarios.

Fixed fixtures cover all six instructions on both token programs, renounce,
prefunding, multisigs and metadata/group transfers. Each measurement includes
CPIs but excludes setup; close paths use independent snapshots. These are
representative instruction costs, not worst-case transaction budgets or
measurements of outer PDA-caller overhead.
