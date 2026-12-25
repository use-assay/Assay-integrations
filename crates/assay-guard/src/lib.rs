#![no_std]
//! Ask an Assay registry about an asset, and refuse unless the answer is clear.
//!
//! [`require_safe`] is the whole interface. It returns the attestation it relied
//! on, or a [`Refusal`]. A registry that has no answer, fails, or answers in a
//! shape this crate does not know is a refusal, never a pass.
//!
//! An asset that passes is attested, recent and within the policy. That is not
//! the same as safe, and it is only as good as the registry address and the
//! attester behind it.

use assay_gate::{check_policy, PolicyViolation, Safety, SafetyRegistryClient};
use soroban_sdk::{contracterror, contracttype, Address, Env};

/// Re-exported so that a caller's masks come from the same commit as the guard.
pub use assay_gate;

/// The highest severity the registry stores.
pub const MAX_SEVERITY: u32 = 4;

/// What a contract is willing to accept.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Refuse anything more severe. 0 to 4.
    pub max_severity: u32,
    /// Refuse an attestation older than this. Zero is not allowed: the registry
    /// reads it as "never expires" and `assay-gate` as "this second only".
    pub max_age_secs: u64,
    /// Refuse an asset with any of these mechanics, whatever its severity.
    pub refused_mechanics: u32,
}

impl Policy {
    /// Call this where a policy is set, so a bad one fails there and not at the
    /// first deposit. [`require_safe`] checks again.
    pub fn validate(&self) -> Result<(), Refusal> {
        if self.max_severity > MAX_SEVERITY || self.max_age_secs == 0 {
            return Err(Refusal::InvalidPolicy);
        }
        Ok(())
    }
}

/// Why an asset was refused. The codes are part of this crate's interface.
#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Refusal {
    /// The policy itself makes no sense.
    InvalidPolicy = 1,
    /// The registry could not be asked, or its answer could not be read.
    RegistryUnavailable = 2,
    /// Never attested, or revoked. The registry does not say which.
    Unattested = 3,
    /// The attestation is older than the policy allows.
    Stale = 4,
    /// Too severe for the policy.
    SeverityTooHigh = 5,
    /// The attestation contradicts itself.
    Inconsistent = 6,
    /// The issuer holds a power the policy refuses.
    IssuerCanTakeIt = 7,
}

/// Returns the attestation for `asset` if it satisfies `policy`.
///
/// `registry` must be an address you chose. Taking it from a caller lets them
/// supply a registry that approves everything.
pub fn require_safe(
    env: &Env,
    registry: &Address,
    asset: &Address,
    policy: &Policy,
) -> Result<Safety, Refusal> {
    policy.validate()?;
    let safety = match SafetyRegistryClient::new(env, registry).try_get_safety(asset) {
        Ok(Ok(Some(safety))) => safety,
        Ok(Ok(None)) => return Err(Refusal::Unattested),
        Ok(Err(_)) | Err(_) => return Err(Refusal::RegistryUnavailable),
    };
    check_policy(
        &safety,
        env.ledger().timestamp(),
        policy.max_severity,
        policy.max_age_secs,
        policy.refused_mechanics,
    )
    .map_err(|violation| match violation {
        PolicyViolation::AttestationStale => Refusal::Stale,
        PolicyViolation::SeverityTooHigh => Refusal::SeverityTooHigh,
        PolicyViolation::Inconsistent => Refusal::Inconsistent,
        PolicyViolation::IssuerCanTakeIt => Refusal::IssuerCanTakeIt,
    })?;
    Ok(safety)
}
