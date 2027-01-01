# Backlog

Ideas that are ready to start. Open an issue before you begin, so two people do not do the same
one. None of them needs a change to `crates/assay-guard`.

## New examples

Each one follows [adding an integration](adding-an-integration.md).

| Idea | Why it is worth having |
|---|---|
| Escrow between two parties | The asset can turn bad between deposit and release. Show both ways out: release and refund |
| A pool that takes two assets | Both must pass or neither goes in. Record the cost of two checks |
| Vesting paid out over months | Checked once at the start and never again. Show what the beneficiary is exposed to |
| A vault that asks the allowlist | Shows one contract using the other, and what the extra call costs |
| A vault whose policy can change after a delay | Shows how to loosen a policy without surprising depositors |

## Tests

| Idea | Done when |
|---|---|
| Random attestations and policies against the guard | Nothing over the ceiling, too old or with a refused power is ever accepted, in a bounded CI run |
| The vault with a token that calls back into it | A test shows what the token can and cannot do during `transfer` |
| Random lists, unlistings and passing time on the allowlist | `check` never passes without a live listing |

## Needs a decision first

| Question | Why it is open |
|---|---|
| Should there be a helper that asks two registries and needs both to agree? | It answers row 2 of the [threat model](threat-model.md), at about twice the cost |
