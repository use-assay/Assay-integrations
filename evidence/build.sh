#!/usr/bin/env bash
# Compiles the contracts that `make evidence` measures.
#
# soroban-sdk refuses a WASM build that the Stellar CLI did not start, because a
# deployable contract needs steps only the CLI does. These are measured and thrown
# away, so the version it looks for is set by hand. Do not deploy them.
set -euo pipefail
cd "$(dirname "$0")/.."
export STELLAR_CLI_VERSION=30.0.0
build() { cargo build --quiet --release --locked --target wasm32v1-none "$@"; }

build -p assay-example-vault -p assay-example-allowlist -p evidence-gated -p evidence-bare

# The registry is built inside Assay's own workspace, at the pinned commit, so it
# gets Assay's build settings and lock file.
registry=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json,sys
print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "assay-safety-registry"))')
build --manifest-path "$registry" --target-dir "$PWD/target/registry"
