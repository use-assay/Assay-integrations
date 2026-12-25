# ADR 0001: one function that returns a reason

Status: accepted, 2026-12-25

`require_safe` returns the attestation or a `Refusal`. There is no version that returns a
bool, and none that panics.

- A bool loses the reason, and a caller who ignores it has checked nothing. A `Result`
  that is ignored is a compiler warning.
- The registry is called through its `try_` client, so a registry that panics becomes a
  refusal with a code.
- The policy is checked on every call as well as when it is set. It can arrive from
  storage or an argument without passing through `validate`.

Left out until someone needs them: agreement between several attesters, a minimum
evidence encoding version, and a check of the registry's `version()` on every call.
