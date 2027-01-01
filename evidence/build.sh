#!/usr/bin/env bash
# Builds the contracts that `make evidence` measures, the way they would be built to
# deploy them. Another CLI version can give other sizes, so it has to be this one.
set -euo pipefail
cd "$(dirname "$0")/.."
version=30.1.0
if [[ "$(stellar --version 2>/dev/null)" != *"stellar $version "* ]]; then
  echo "make evidence needs Stellar CLI $version: https://github.com/stellar/stellar-cli/releases/tag/v$version" >&2
  exit 1
fi
build() { stellar contract build --locked --out-dir "$PWD/target/evidence" "$@" >/dev/null; }

for package in assay-example-vault assay-example-allowlist evidence-gated evidence-bare; do
  build --package "$package"
done

# The registry is built inside Assay's own workspace, at the pinned commit, so it
# gets Assay's build settings and lock file.
registry=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json,sys
print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "assay-safety-registry"))')
CARGO_TARGET_DIR="$PWD/target/registry" build --manifest-path "$registry" --package assay-safety-registry
