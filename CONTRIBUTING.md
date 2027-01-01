# Contributing

Start with [your first 15 minutes](docs/first-15-minutes.md). It takes you from a clone to a
change that the tests catch.

## Open to anyone

- A new example contract. Open an issue first, then follow
  [adding an integration](docs/adding-an-integration.md).
- More hostile tests for the guard and the examples.
- Documentation, including places where it is wrong or unclear.

[The backlog](docs/backlog.md) has ideas that are ready to start.

## Ask before you start

A mistake in these lets a bad asset into somebody else's contract, so the maintainer decides on
them:

- `crates/assay-guard`: the order of the checks, the `Refusal` codes and the `Policy` fields.
  Other contracts are compiled against all three.
- The Assay commit pinned in `Cargo.toml`.
- `.github/`, `deny.toml` and `rust-toolchain.toml`.

## Pull requests

- One change each, with a test that fails without it.
- `make test lint check-wasm evidence` passes.
- If a cost or size changed, run `UPDATE_EVIDENCE=1 make evidence` and say why it changed.
- Say what you could not check.
