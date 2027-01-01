# Threat model

For a contract that uses `assay-guard` to decide whether to take an asset in. Assay's own
[threat model](https://github.com/use-assay/Assay/blob/main/docs/threat-model.md) covers the
scanner and the registry.

**What is protected:** the assets of people using your contract, from an asset whose issuer can
freeze, take back or has faked it. **What is trusted:** the registry address you chose, whoever
holds its admin key, and the scan behind each attestation.

| # | What goes wrong | What stops it | What is left |
|---|---|---|---|
| 1 | A caller supplies a registry that approves everything | Nothing in the guard. The vault fixes the address when it is created | Any contract that takes the address from a caller is open. `an_impostor_registry_is_believed` shows it |
| 2 | The registry's admin key is stolen, and a scam is attested clear | Nothing here | You accept the scam until the attestation is replaced. The guard asks one attester, not a quorum |
| 3 | An asset turns bad after it was attested | The window. `an_attestation_expires_one_second_after_the_window` | Everything until the window closes. A shorter window means someone must attest more often |
| 4 | Nobody attests again | Deposits stop. `deposits_stop_when_the_attestation_expires` | Your contract takes nothing in. This was the state of every live attestation on 2026-12-30 |
| 5 | The registry fails, is upgraded or changes shape | It is a refusal, not a pass. `a_registry_that_panics_is_a_refusal_not_a_crash`, `an_older_answer_with_a_field_missing_is_refused` | Deposits stop. The vault has no admin, so it cannot be pointed elsewhere |
| 6 | The registry uses up the transaction's budget | Nothing. The call cannot be caught | The transaction fails. Nothing is taken in, and withdrawals do not call the registry |
| 7 | An attestation contradicts itself | `clawback_marked_harmless_is_refused_by_the_most_permissive_policy` | Only the contradictions `assay-gate` knows |
| 8 | An attestation is stamped in the future | Nothing. It counts as fresh. `a_stamp_from_the_future_counts_as_fresh` | The registry stamps with ledger time, so this needs a registry that lies |
| 9 | A bad token contract runs code during the check | The check comes before any call to the asset | An accepted token still runs in `transfer`. The balance is written before that call |
| 10 | Holders are trapped when their asset is refused later | Withdrawals are not checked. `holders_can_leave_after_the_asset_is_refused` | The issuer can still freeze the token itself |
| 11 | The policy is too loose | Severity over 4 and a window of zero are refused | A loose policy that is valid is obeyed. `a_loose_policy_lets_the_issuer_empty_the_vault` |
| 12 | The allowlist's admin approves a bad asset | Assay is asked when it is listed and at every `check`. `the_admin_cannot_list_what_assay_refuses`, `a_listing_does_not_protect_an_asset_that_turns_bad` | Nothing stops the admin approving an asset Assay is wrong about |
| 13 | The allowlist's admin key is stolen or lost | A thief can list only what Assay passes. Every listing ends within 30 days. `a_listing_lasts_at_most_thirty_days` | A thief can unlist everything, and the admin cannot be replaced. Either way nothing new gets in |
| 14 | A contract asks the allowlist before letting people out | Nothing. The allowlist cannot tell why it is asked | Holders are trapped as soon as a listing runs out |

## Not covered

Price, liquidity, whether an issuer is solvent or honest, and bugs in the contract that uses the
guard. None of this code has been audited.
