//! The guard against the real registry contract, at the pinned commit.

use assay_gate as gate;
use assay_guard::{require_safe, Policy, Refusal};
use assay_safety_registry as registry;
use registry::{SafetyRegistry, SafetyRegistryClient};
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, BytesN, Env};

const DAY: u64 = 24 * 60 * 60;
const NOW: u64 = 1_800_000_000;

/// Refuses freezing and clawback, and anything over medium severity.
const CUSTODY: Policy = Policy {
    max_severity: 2,
    max_age_secs: DAY,
    refused_mechanics: gate::MECH_AUTH_REVOCABLE | gate::MECH_CLAWBACK_ENABLED,
};

struct World {
    env: Env,
    registry: Address,
    asset: Address,
}

impl World {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(NOW);
        let registry = env.register(SafetyRegistry, ());
        SafetyRegistryClient::new(&env, &registry).init(&Address::generate(&env));
        let asset = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        World {
            env,
            registry,
            asset,
        }
    }

    fn attested(severity: u32, flags: u32) -> Self {
        let world = Self::new();
        let hash = BytesN::from_array(&world.env, &[7; 32]);
        SafetyRegistryClient::new(&world.env, &world.registry).attest(
            &world.asset,
            &severity,
            &flags,
            &hash,
            &registry::MAX_PREIMAGE_VERSION,
        );
        world
    }

    fn check(&self, policy: &Policy) -> Result<gate::Safety, Refusal> {
        // Read from inside a contract, as an integrator would.
        let caller = self.env.register(SafetyRegistry, ());
        self.env.as_contract(&caller, || {
            require_safe(&self.env, &self.registry, &self.asset, policy)
        })
    }
}

#[test]
fn a_clean_asset_passes_and_the_attestation_comes_back() {
    let safety = World::attested(0, 0).check(&CUSTODY).unwrap();
    assert_eq!((safety.severity, safety.attested_at), (0, NOW));
}

#[test]
fn an_asset_nobody_attested_is_refused() {
    assert_eq!(World::new().check(&CUSTODY), Err(Refusal::Unattested));
}

#[test]
fn a_revoked_asset_is_refused() {
    let world = World::attested(0, 0);
    SafetyRegistryClient::new(&world.env, &world.registry).revoke(&world.asset);
    assert_eq!(world.check(&CUSTODY), Err(Refusal::Unattested));
}

#[test]
fn an_attestation_expires_one_second_after_the_window() {
    let world = World::attested(0, 0);
    world.env.ledger().set_timestamp(NOW + DAY);
    assert!(world.check(&CUSTODY).is_ok());
    world.env.ledger().set_timestamp(NOW + DAY + 1);
    assert_eq!(world.check(&CUSTODY), Err(Refusal::Stale));
}

/// USDC as Assay attested it: the ceiling alone would let it in.
#[test]
fn an_issuer_that_can_freeze_is_refused_under_the_ceiling() {
    let world = World::attested(2, gate::MECH_AUTH_REVOCABLE | gate::MECH_DOMAIN_UNVERIFIED);
    assert_eq!(world.check(&CUSTODY), Err(Refusal::IssuerCanTakeIt));
    let tolerant = Policy {
        refused_mechanics: 0,
        ..CUSTODY
    };
    assert!(world.check(&tolerant).is_ok());
}

/// DOGE as Assay attested it: a known scam whose issuer has no special powers,
/// so the mechanics mask alone would let it in.
#[test]
fn a_blocklisted_asset_with_no_issuer_powers_is_refused() {
    let world = World::attested(4, gate::MECH_DOMAIN_UNVERIFIED | gate::MECH_BLOCKLISTED);
    assert_eq!(world.check(&CUSTODY), Err(Refusal::SeverityTooHigh));
}

#[test]
fn a_policy_that_makes_no_sense_is_refused_even_for_a_clean_asset() {
    let world = World::attested(0, 0);
    for policy in [
        Policy {
            max_age_secs: 0,
            ..CUSTODY
        },
        Policy {
            max_severity: 5,
            ..CUSTODY
        },
    ] {
        assert_eq!(policy.validate(), Err(Refusal::InvalidPolicy));
        assert_eq!(world.check(&policy), Err(Refusal::InvalidPolicy));
    }
}

#[test]
fn an_address_that_is_not_a_registry_is_refused() {
    let mut world = World::attested(0, 0);
    world.registry = world.asset.clone();
    assert_eq!(world.check(&CUSTODY), Err(Refusal::RegistryUnavailable));
    world.registry = Address::generate(&world.env);
    assert_eq!(world.check(&CUSTODY), Err(Refusal::RegistryUnavailable));
}

/// Every severity and every set of mechanics the registry accepts, against every
/// ceiling. The expected answer is worked out here without `check_policy`.
#[test]
fn nothing_outside_the_policy_passes() {
    let (mut passed, mut refused) = (0, 0);
    for severity in 0..=4 {
        for flags in 0..64 {
            let world = World::new();
            let hash = BytesN::from_array(&world.env, &[7; 32]);
            let written = SafetyRegistryClient::new(&world.env, &world.registry).try_attest(
                &world.asset,
                &severity,
                &flags,
                &hash,
                &registry::MAX_PREIMAGE_VERSION,
            );
            for max_severity in 0..=4 {
                let policy = Policy {
                    max_severity,
                    ..CUSTODY
                };
                let allowed = written.is_ok()
                    && severity <= max_severity
                    && flags & CUSTODY.refused_mechanics == 0;
                assert_eq!(
                    world.check(&policy).is_ok(),
                    allowed,
                    "severity {severity} flags {flags} ceiling {max_severity}"
                );
                if allowed {
                    passed += 1;
                } else {
                    refused += 1;
                }
            }
        }
    }
    assert!(passed > 0 && refused > passed);
}

/// What the guard relies on. A new registry version must be read before it is
/// trusted, so this fails when the pinned commit moves to one.
#[test]
fn the_registry_is_the_version_this_was_written_against() {
    assert_eq!(registry::INTERFACE_VERSION, 6);
}
