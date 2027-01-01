.PHONY: test lint check-wasm evidence deps

test:
	cargo test --locked

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

# Everything has to compile for the target contracts run on. soroban-sdk stops any
# such build that is not run by the Stellar CLI, because a deployable contract needs
# steps only the CLI does. This is only a check and keeps no artifact.
check-wasm:
	STELLAR_CLI_VERSION=30.1.0 cargo check --locked --target wasm32v1-none

# Measures the compiled contracts and checks docs/gate-behaviour.md against them.
# UPDATE_EVIDENCE=1 writes the new figures instead. Needs Stellar CLI 30.1.0.
evidence:
	./evidence/build.sh
	cargo test --locked -p evidence

# Known vulnerabilities, licences and sources. Needs cargo-deny. The second part
# checks the reason deny.toml gives for what it ignores.
deps:
	cargo deny --locked check
	@tree=$$(cargo tree --locked --target wasm32v1-none --edges normal) || exit 1; \
	if echo "$$tree" | grep crypto-bigint; then \
		echo "crypto-bigint is now compiled into a contract: see deny.toml"; exit 1; fi
