RUST_TOOLCHAIN_NIGHTLY = nightly-2026-01-22
SOLANA_CLI_VERSION = 4.2.2
CARGO_BUILD_SBF_VERSION = 4.2.0
PLATFORM_TOOLS_VERSION = v1.56
SBPF_ARCH = v3
CODAMA_CLI_VERSION = 0.13.2
CODAMA_IDL_PACKAGES = interface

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
	cargo spellcheck --code 1 $(ARGS)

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

generate-clients: generate-idl-workspace
	pnpm codama run js $(ARGS)
	pnpm codama run rust $(ARGS)
	cargo $(nightly) fmt --manifest-path clients/rust/Cargo.toml

generate-idl-workspace:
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
check-all: audit format-check-interface format-check-clients-rust format-check-program \
	clippy-interface clippy-clients-rust clippy-program \
	build-sbf-program test-interface test-clients-rust test-program bench-program \
	generate-clients test-js-clients-js
	git diff --exit-code -- idl.json clients/js/src/generated clients/rust/src/generated program/benches/compute_units.md
