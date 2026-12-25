//! The guard against registries that misbehave.

use assay_gate::{Safety, MECH_CLAWBACK_ENABLED};
use assay_guard::{require_safe, Policy, Refusal};
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{contract, contractimpl, contracttype, symbol_short, Address, BytesN, Env};

const NOW: u64 = 1_800_000_000;
const PERMISSIVE: Policy = Policy {
    max_severity: 4,
    max_age_secs: 60,
    refused_mechanics: 0,
};

/// Answers with whatever attestation it was given.
#[contract]
struct Stub;

#[contractimpl]
impl Stub {
    pub fn __constructor(env: Env, answer: Safety) {
        env.storage()
            .instance()
            .set(&symbol_short!("answer"), &answer);
    }
    pub fn get_safety(env: Env, _asset: Address) -> Option<Safety> {
        env.storage().instance().get(&symbol_short!("answer"))
    }
}

#[contract]
struct Panics;

#[contractimpl]
impl Panics {
    pub fn get_safety(_env: Env, _asset: Address) -> Option<Safety> {
        panic!("out of order")
    }
}

/// The attestation as an older registry stored it, before `preimage_version`.
#[contracttype]
#[derive(Clone)]
struct OldSafety {
    severity: u32,
    flags: u32,
    evidence_hash: BytesN<32>,
    attested_at: u64,
}

mod old {
    use super::*;

    #[contract]
    pub struct OldRegistry;

    #[contractimpl]
    impl OldRegistry {
        pub fn get_safety(env: Env, _asset: Address) -> Option<OldSafety> {
            Some(OldSafety {
                severity: 0,
                flags: 0,
                evidence_hash: BytesN::from_array(&env, &[7; 32]),
                attested_at: env.ledger().timestamp(),
            })
        }
    }
}

fn env() -> Env {
    let env = Env::default();
    env.ledger().set_timestamp(NOW);
    env
}

fn answer(env: &Env, severity: u32, flags: u32, attested_at: u64) -> Safety {
    Safety {
        severity,
        flags,
        evidence_hash: BytesN::from_array(env, &[7; 32]),
        attested_at,
        preimage_version: 1,
    }
}

fn check(env: &Env, registry: &Address) -> Result<Safety, Refusal> {
    let caller = env.register(Panics, ());
    env.as_contract(&caller, || {
        require_safe(env, registry, &Address::generate(env), &PERMISSIVE)
    })
}

#[test]
fn a_registry_that_panics_is_a_refusal_not_a_crash() {
    let env = env();
    let registry = env.register(Panics, ());
    assert_eq!(check(&env, &registry), Err(Refusal::RegistryUnavailable));
}

#[test]
fn an_older_answer_with_a_field_missing_is_refused() {
    let env = env();
    let registry = env.register(old::OldRegistry, ());
    assert_eq!(check(&env, &registry), Err(Refusal::RegistryUnavailable));
}

/// The real registry will not store this, and the guard does not rely on that.
#[test]
fn clawback_marked_harmless_is_refused_by_the_most_permissive_policy() {
    let env = env();
    let registry = env.register(Stub, (answer(&env, 0, MECH_CLAWBACK_ENABLED, NOW),));
    assert_eq!(check(&env, &registry), Err(Refusal::Inconsistent));
}

/// Kept from `assay-gate`: a stamp from the future counts as new, not as stale.
/// The real registry stamps with ledger time, so it cannot write one.
#[test]
fn a_stamp_from_the_future_counts_as_fresh() {
    let env = env();
    let registry = env.register(Stub, (answer(&env, 0, 0, NOW + 3600),));
    assert!(check(&env, &registry).is_ok());
}

/// Not a defence. Whoever picks the registry address decides the answer.
#[test]
fn an_impostor_registry_is_believed() {
    let env = env();
    let impostor = env.register(Stub, (answer(&env, 0, 0, NOW),));
    assert!(check(&env, &impostor).is_ok());
}
