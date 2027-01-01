# assay-integrations

Guard code for Soroban contracts that check an asset with
[Assay](https://github.com/use-assay/Assay) before accepting it.

**Status: pre-alpha, not audited, not on crates.io, not deployed.**

| | |
|---|---|
| [`crates/assay-guard`](crates/assay-guard/src/lib.rs) | The guard: one function that returns the attestation or a reason to refuse |
| [`contracts/vault`](contracts/vault/src/lib.rs) | A token vault built on it, tested with real Stellar Asset Contracts |
| [`contracts/allowlist`](contracts/allowlist/src/lib.rs) | A list of approved assets for other contracts to ask, where approvals run out |

## What it does

Assay scans Stellar assets for what their issuer can do to a holder, such as freezing or
clawing back a balance, and writes the result to an on-chain registry. `assay-guard`
reads that registry from your contract and refuses the asset unless the answer is clear.

```rust
use assay_guard::{assay_gate, require_safe, Policy, Refusal};
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env};

#[contracttype]
enum Key {
    Registry,
    Policy,
}

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn __constructor(env: Env, registry: Address) -> Result<(), Refusal> {
        let policy = Policy {
            max_severity: 2,
            max_age_secs: 24 * 60 * 60,
            refused_mechanics: assay_gate::MECH_AUTH_REVOCABLE | assay_gate::MECH_CLAWBACK_ENABLED,
        };
        policy.validate()?;
        env.storage().instance().set(&Key::Registry, &registry);
        env.storage().instance().set(&Key::Policy, &policy);
        Ok(())
    }

    pub fn deposit(env: Env, from: Address, asset: Address, amount: i128) -> Result<(), Refusal> {
        from.require_auth();
        let registry: Address = env.storage().instance().get(&Key::Registry).unwrap();
        let policy: Policy = env.storage().instance().get(&Key::Policy).unwrap();
        require_safe(&env, &registry, &asset, &policy)?;
        // The asset passed. Check `amount`, then transfer.
        let _ = amount;
        Ok(())
    }
}
```

The tests compile this example and check that it refuses an unattested asset.

## What it refuses

| Code | `Refusal` | When |
|---|---|---|
| 1 | `InvalidPolicy` | A severity over 4, or a freshness window of zero |
| 2 | `RegistryUnavailable` | The call failed, or the answer could not be read |
| 3 | `Unattested` | Never attested, or revoked |
| 4 | `Stale` | Older than the policy allows |
| 5 | `SeverityTooHigh` | Over the policy's ceiling |
| 6 | `Inconsistent` | The attestation contradicts itself |
| 7 | `IssuerCanTakeIt` | The issuer has a power the policy refuses |

Set both the ceiling and the mechanics. A freeze-capable issuer can sit under the
ceiling, and a blocklisted scam can have no issuer powers at all. The tests hold one of
each.

[What it does, and what it costs](docs/gate-behaviour.md) shows each of these happening to
compiled contracts, and what the guard says about nine real assets. It uses about 0.2% of a
transaction's instruction limit and adds about 1.3 KB to a contract.

A window of zero is refused because the registry reads it as "never expires" and
`assay-gate` reads it as "this second only".

## The vault

It shows three decisions a real integration has to make:

- **Deposits are checked, withdrawals are not.** When an asset turns bad, or the registry
  stops answering, the people already holding it must still be able to leave.
- **The check comes before any call to the asset.** A refused token contract never runs.
- **There is no admin.** Nobody can loosen the policy, and nobody can repair it either: if
  the registry moves, the vault takes no more deposits.

One of its tests shows the loss a loose policy allows: an issuer claws back everything the
vault holds, and depositors are left with balances it cannot pay.

## The allowlist

Some teams want a person to approve each asset as well. Here an asset passes only if the admin
listed it, the listing has not run out, and Assay still vouches for it. The admin cannot list an
asset Assay refuses, and a listing does not protect one that turns bad. Listings last 30 days at
most, so an approval nobody renews ends by itself.

Contracts that use it should ask on the way in only, for the same reason as the vault.

## What it cannot do

- **It does not say an asset is safe.** It says Assay attested it, recently, within your
  policy. An issuer can change its flags after the attestation.
- **It believes the registry you name.** Never take that address from a caller. A test
  shows an impostor registry being believed.
- **It needs someone to keep attesting.** On 2026-12-30 every attestation in Assay's testnet
  registry was over 100 days old, so a policy with a one-day window refused them all.
- It does not check later. An asset accepted today can be refused tomorrow while you
  still hold it.
- It cannot catch running out of the transaction's resource limits. That fails the whole
  transaction.

The [threat model](docs/threat-model.md) lists what is and is not defended against.

## Versions

`assay-gate` and the registry used in the tests come from one Assay commit, named in
[Cargo.toml](Cargo.toml). It has registry interface version 6. A deployed registry can be
older: call its `version()` before relying on it. If its answer has a different shape,
the guard refuses every asset, and a test shows that too.

## Development

rustup installs the pinned toolchain.

```sh
git clone https://github.com/use-assay/assay-integrations.git
cd assay-integrations
make test lint check-wasm evidence
```

New here? Start with [your first 15 minutes](docs/first-15-minutes.md), then
[CONTRIBUTING.md](CONTRIBUTING.md). Report anything that gets past the guard
[privately](SECURITY.md).

## Licence

Apache-2.0
