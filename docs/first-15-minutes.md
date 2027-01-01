# Your first 15 minutes

From a clone to a change that the tests catch. You need Git and
[rustup](https://rustup.rs). Step 3 also needs Python 3 and
[Stellar CLI 30.1.0](https://github.com/stellar/stellar-cli/releases/tag/v30.1.0). You can skip it:
CI runs it on every pull request.

## 1. Run the tests

```sh
git clone https://github.com/use-assay/assay-integrations.git
cd assay-integrations
make test
```

The first run downloads the pinned toolchain and builds everything, which takes a few minutes.

## 2. Break the rule that matters most

In `contracts/vault/src/lib.rs`, find this line in `deposit`:

```rust
Self::check(env.clone(), asset.clone()).map_err(|_| Error::AssetRefused)?;
```

Put `//` in front of it and run `make test` again. Two tests fail, and their names say what
went wrong. Undo it:

```sh
git checkout contracts/vault/src/lib.rs
```

## 3. See what it costs

```sh
make evidence
```

This compiles the contracts and compares them with [gate-behaviour.md](gate-behaviour.md). That
page shows what the guard says about nine real assets.

## 4. Choose something to do

- [The backlog](backlog.md) lists ideas that are ready to start.
- [Adding an integration](adding-an-integration.md) is the guide for a new example.
- [CONTRIBUTING.md](../CONTRIBUTING.md) says what to ask about first.
