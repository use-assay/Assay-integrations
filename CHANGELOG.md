# Changelog

Nothing has been released. The maintainer cuts releases: see the
[release checklist](docs/release-checklist.md).

`assay-guard` is what other contracts compile in, so a version number is about the guard. A new
`Refusal` code, a changed `Policy` field or a different order of checks is a breaking change.

## Unreleased, to be 0.1.0

### Added

- `assay-guard`: `require_safe` returns Assay's attestation for an asset, or one of seven reasons
  to refuse it.
- `contracts/vault`: an example that holds tokens. Deposits are checked, withdrawals are not.
- `contracts/allowlist`: an example for teams that also approve each asset by hand. Approvals
  last 30 days at most, and Assay can overrule them.
- `docs/gate-behaviour.md`: what the compiled guard does, for every refusal and nine real assets,
  with its cost and size.
- A threat model, and a guide to adding an example.

### Known limits

- Not audited, and not deployed anywhere.
- On 2026-12-30 every attestation in Assay's testnet registry was over 100 days old. A policy with
  a sensible window refuses them all until somebody attests again.
- The guard asks one registry. Whoever holds that registry's admin key is trusted completely.

### Corrections

- 2027-01-01: `gate-behaviour.md` said the guard adds 3 163 bytes and the vault is 24 571. They are
  1 275 and 6 421. The old figures, published on 2026-12-31, came from files the Stellar CLI had
  not finished building, so they still held descriptions of types that a deployed contract does not
  carry. Instruction counts were up to about a tenth too high for the same reason. Nobody using the guard
  has to do anything.
