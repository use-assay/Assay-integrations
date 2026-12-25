.PHONY: test lint check-wasm

test:
	cargo test --workspace --locked

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

# The guard has to compile for the target contracts run on. soroban-sdk stops any
# such build that is not run by the Stellar CLI, because a deployable contract needs
# steps only the CLI does. This checks a library and keeps no artifact, so it says so.
check-wasm:
	STELLAR_CLI_VERSION=30.0.0 cargo check -p assay-guard --locked --target wasm32v1-none
