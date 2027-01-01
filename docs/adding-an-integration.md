# Adding an integration

An integration is a contract in `contracts/` that uses the guard to decide about an asset. Copy the
example closest to yours:

- [`contracts/vault`](../contracts/vault/src/lib.rs) holds tokens.
- [`contracts/allowlist`](../contracts/allowlist/src/lib.rs) holds none. It answers other contracts.

## What it must do

1. Take the registry address and the `Policy` when it is created, and call `policy.validate()`
   there. Never take either from a caller.
2. Call `require_safe` before any call to the asset, wherever value comes **in**.
3. Ask again every time. Do not store "this asset passed" and rely on it later: the asset can turn
   bad, and the attestation can expire, while your note still says yes.
4. Leave the way **out** unchecked. If you think yours needs a check, write an ADR first.
5. Tell the user why an asset was refused, as the vault's `check` does.
6. Say in the crate's first lines that it is an example and not audited.

## Tests it must have

Use the real registry and a real Stellar Asset Contract, as both examples do.

- A clean asset is accepted.
- An unattested asset is not, and nothing is stored.
- An attestation that expires stops new entries.
- So does an asset that turns bad after it was accepted once.
- Nobody can act for someone else, or for the admin if there is one. Use `mock_auths` with the
  wrong signer, because `mock_all_auths` allows everything and proves nothing here.
- A policy that makes no sense is refused at creation.

If it holds tokens:

- They really move when an asset is accepted, and do not when it is refused.
- After an asset is refused, whoever is already in can still get out.

## Checking it

```sh
make test lint check-wasm evidence
```

The workspace finds a new crate in `contracts/` by itself, but these commands will not change
`Cargo.lock` and stop if it is out of date. Run `cargo check` once first, and commit the lock file.
`make evidence` needs Python 3 and
[Stellar CLI 30.1.0](https://github.com/stellar/stellar-cli/releases/tag/v30.1.0).

If yours should appear in [gate-behaviour.md](gate-behaviour.md), add it to `evidence/Cargo.toml`
and to the list of crates in `evidence/build.sh`, and add its calls and size to
`evidence/tests/evidence.rs`. Then run `UPDATE_EVIDENCE=1 make evidence`.
