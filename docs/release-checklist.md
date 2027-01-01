# Release checklist

For the maintainer. A release here is a Git tag. `assay-guard` cannot go on crates.io yet, because
it gets `assay-gate` from a Git commit and crates.io does not accept that.

## Before

- [ ] `main` is green, including `ci-ok` and the latest `deps` run.
- [ ] `make test lint check-wasm evidence deps` passes on a clean clone.
- [ ] The Assay commit in `Cargo.toml` is the one you want people to rely on. Moving it is a pull
      request of its own.
- [ ] Nothing reported privately is still open.
- [ ] The README, threat model and changelog are true today. Check the age of the testnet
      attestations again: both the README and the changelog give a date for it.
- [ ] In a pull request: set `version` in `Cargo.toml`, run `cargo check` to update the lock file,
      and give the changelog section its number and date.
- [ ] The README status line says "released, not audited" in place of "pre-alpha", and shows how to
      depend on the tag.

## Try it as a stranger

In an empty project, outside this repository, depend on the merged commit:

```toml
[dependencies]
soroban-sdk = "30.1.0"
assay-guard = { git = "https://github.com/use-assay/assay-integrations", rev = "<commit>" }
```

- [ ] Paste in the README example, with `#![no_std]` above it. Copy the `[profile.release]` section
      from this repository's `Cargo.toml`, and set `crate-type = ["cdylib"]` under `[lib]`.
- [ ] `stellar contract build` succeeds.

This was done for commit `07cbb73` on 2027-01-01.

## Release

- [ ] `git tag -s v0.1.0 <commit>` and push the tag.
- [ ] Publish the release with the changelog section as its notes. Say that it is not audited.
- [ ] Repeat the stranger test with `tag = "v0.1.0"`.

Never move a tag. If a release is wrong, follow [this guide](wrong-published-figure.md).

## Repository settings

These can only be changed on GitHub:

- [ ] `main` needs a pull request, the `ci-ok` check, and review from the code owner.
- [ ] Private vulnerability reporting is on. Then point `SECURITY.md` at it.
