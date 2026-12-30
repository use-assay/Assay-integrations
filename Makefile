.PHONY: test lint check-wasm evidence

test:
	cargo test --locked

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

# Everything has to compile for the target contracts run on. soroban-sdk stops any
# such build that is not run by the Stellar CLI, because a deployable contract needs
# steps only the CLI does. This is only a check and keeps no artifact.
check-wasm:
	STELLAR_CLI_VERSION=30.0.0 cargo check --workspace --locked --target wasm32v1-none

# Measures the compiled contracts and checks docs/gate-behaviour.md against them.
# UPDATE_EVIDENCE=1 writes the new figures instead.
evidence:
	./evidence/build.sh
	cargo test --locked -p evidence
