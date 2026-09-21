RUST_TOOLCHAIN_NIGHTLY = nightly-2026-01-22
SOLANA_CLI_VERSION = 4.2.2
CARGO_BUILD_SBF_VERSION = 4.2.0
PLATFORM_TOOLS_VERSION = v1.56
SBPF_ARCH = v3
CODAMA_CLI_VERSION = 0.13.2
CODAMA_IDL_PACKAGES = interface
TOKEN_2022_TEST_ELF = target/deploy/spl_token_2022-11.0.0.so
TOKEN_2022_TEST_SHA256 = 9bbf90b30e06778ca0feca100b29f0eeb9be576ae024f6323cc207308f51a5d1

nightly = +${RUST_TOOLCHAIN_NIGHTLY}

# Maps a `dir-subdir` pattern target to a `dir/subdir` path; see solana-program/actions.
pattern-dir = $(firstword $(subst -, ,$1))
find-pattern-dir = $(findstring $(call pattern-dir,$1)-,$1)
make-path = $(subst $(call find-pattern-dir,$1),$(subst -,/,$(call find-pattern-dir,$1)),$1)

rust-toolchain-nightly:
	@echo ${RUST_TOOLCHAIN_NIGHTLY}

solana-cli-version:
	@echo ${SOLANA_CLI_VERSION}

cargo-nightly:
	cargo $(nightly) $(ARGS)

# Unmaintained-crate warnings inherited from Agave dependencies.
audit:
	cargo audit \
		--ignore RUSTSEC-2024-0388 \
		--ignore RUSTSEC-2024-0436 \
		--ignore RUSTSEC-2025-0141 \
		--ignore RUSTSEC-2025-0161 \
		$(ARGS)

spellcheck:
	cargo spellcheck --cfg scripts/spellcheck.toml --code 1 $(ARGS)

clippy-%:
	cargo $(nightly) clippy --manifest-path $(call make-path,$*)/Cargo.toml \
	  --all-targets \
	  --all-features \
		-- \
		--deny=warnings \
		--deny=clippy::default_trait_access \
		--deny=clippy::arithmetic_side_effects \
		--deny=clippy::manual_let_else \
		--deny=clippy::used_underscore_binding $(ARGS)

format-check-%:
	cargo $(nightly) fmt --check --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

format-rust:
	cargo $(nightly) fmt --all $(ARGS)

powerset-%:
	cargo $(nightly) hack check --feature-powerset --all-targets --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

semver-check-%:
	cargo semver-checks --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

# SBPF v3 with pinned platform-tools; `cargo-build-sbf` must be $(CARGO_BUILD_SBF_VERSION)
# (installed separately: `cargo install cargo-build-sbf --version $(CARGO_BUILD_SBF_VERSION) --locked`).
build-sbf-%:
	cargo build-sbf --manifest-path $(call make-path,$*)/Cargo.toml \
		--arch $(SBPF_ARCH) --tools-version $(PLATFORM_TOOLS_VERSION) $(ARGS)
	@rm -f target/deploy/*-keypair.json

build-doc-%:
	RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo $(nightly) doc --all-features --no-deps --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

test-doc-%:
	cargo $(nightly) test --doc --all-features --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

bench-%:
	SBF_OUT_DIR=$(PWD)/target/deploy cargo $(nightly) bench --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

miri-%:
	cargo $(nightly) miri test --lib --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

check-no-std-core-%:
	cargo $(nightly) hack check \
		--target bpfel-unknown-none \
		--each-feature \
		--exclude-features curve25519 \
		--manifest-path $(call make-path,$*)/Cargo.toml \
		-Zbuild-std=core \
		$(ARGS)

check-no-std-alloc-%:
	cargo $(nightly) hack check \
		--target bpfel-unknown-none \
		--each-feature \
		--manifest-path $(call make-path,$*)/Cargo.toml \
		-Zbuild-std=alloc,core \
		$(ARGS)

format-check-js-%:
	cd $(call make-path,$*) && pnpm install && pnpm format $(ARGS)

lint-js-%:
	cd $(call make-path,$*) && pnpm install && pnpm lint $(ARGS)

test-js-%:
	cd $(call make-path,$*) && pnpm install && pnpm build && pnpm test $(ARGS)

test-%:
	SBF_OUT_DIR=$(PWD)/target/deploy cargo $(nightly) test --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

# Mollusk 0.15.1 bundles Token-2022 v10, which lacks cross-program multisig
# support exercised by these tests. Pin the official v11 release.
$(TOKEN_2022_TEST_ELF):
	mkdir -p target/deploy
	curl --fail --location --output $@.tmp https://github.com/solana-program/token-2022/releases/download/program%40v11.0.0/spl_token_2022-11.0.0.so
	printf '%s  %s\n' '$(TOKEN_2022_TEST_SHA256)' '$@.tmp' | shasum -a 256 -c -
	mv $@.tmp $@

build-test-caller:
	cargo build-sbf --manifest-path program/tests/fixtures/caller/Cargo.toml \
		--sbf-out-dir $(PWD)/target/deploy --arch $(SBPF_ARCH) --tools-version $(PLATFORM_TOOLS_VERSION) -- --locked

verify-test-token: $(TOKEN_2022_TEST_ELF)
	printf '%s  %s\n' '$(TOKEN_2022_TEST_SHA256)' '$(TOKEN_2022_TEST_ELF)' | shasum -a 256 -c -

# Keep the CI cache path and version/checksum key tied to the fixture pin above.
test-token-cache-config:
	@echo 'path=$(TOKEN_2022_TEST_ELF)'
	@echo 'key=$(notdir $(TOKEN_2022_TEST_ELF))-$(TOKEN_2022_TEST_SHA256)'

.PHONY: build-test-caller verify-test-token test-token-cache-config
test-program: build-sbf-program verify-test-token build-test-caller
test-js-clients-js: build-sbf-program verify-test-token
bench-program: build-sbf-program verify-test-token

.PHONY: check-bench-program
check-bench-program: build-sbf-program verify-test-token
	SBF_OUT_DIR=$(PWD)/target/deploy cargo $(nightly) bench --manifest-path program/Cargo.toml --bench compute_units -- --check

generate-clients: generate-idl-workspace
	pnpm codama run js $(ARGS)
	pnpm codama run rust $(ARGS)
	cargo $(nightly) fmt --manifest-path clients/rust/Cargo.toml

.PHONY: test-codegen
test-codegen:
	node --test scripts/event-discriminators.test.mjs

generate-idl-workspace: test-codegen
	@cargo install --locked --version =${CODAMA_CLI_VERSION} codama-cli
	@mkdir -p target/codama-idl
	@$(MAKE) $(addprefix generate-codama-idl-,$(CODAMA_IDL_PACKAGES))
	pnpm codama run idl

generate-codama-idl-%:
	codama-rs generate-idl $(call make-path,$*) \
		--output target/codama-idl/$*.json \
		--pretty \
		$(ARGS)

# Everything CI runs, in order, for a local pre-push check.
check-all: audit spellcheck check-no-std-core-interface check-no-std-alloc-program \
	format-check-interface format-check-clients-rust format-check-program \
	clippy-interface clippy-clients-rust clippy-program \
	build-doc-interface build-doc-program build-doc-clients-rust \
	powerset-interface powerset-program powerset-clients-rust \
	build-sbf-program test-interface test-clients-rust test-program check-bench-program \
	generate-clients format-check-js-clients-js lint-js-clients-js test-js-clients-js
	git diff --exit-code -- idl.json clients/js/src/generated clients/rust/src/generated program/benches/compute_units.md
