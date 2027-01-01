//! The allowlist with the real registry.

use super::*;
use assay_gate::{MECH_AUTH_REVOCABLE, MECH_CLAWBACK_ENABLED};
use assay_safety_registry::{SafetyRegistry, SafetyRegistryClient, MAX_PREIMAGE_VERSION};
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
use soroban_sdk::testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke};
use soroban_sdk::{BytesN, IntoVal};

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 24 * 60 * 60;
/// Long enough that a listing can run out before the attestation does.
const WINDOW: u64 = 7 * DAY;
const CUSTODY: Policy = Policy {
    max_severity: 2,
    max_age_secs: WINDOW,
    refused_mechanics: MECH_AUTH_REVOCABLE | MECH_CLAWBACK_ENABLED,
};

struct World {
    env: Env,
    registry: SafetyRegistryClient<'static>,
    list: AllowlistClient<'static>,
    asset: Address,
}

impl World {
    fn new(policy: &Policy) -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(NOW);
        let registry = SafetyRegistryClient::new(&env, &env.register(SafetyRegistry, ()));
        registry.init(&Address::generate(&env));
        let admin = Address::generate(&env);
        let list = env.register(Allowlist, (&admin, &registry.address, policy.clone()));
        World {
            asset: env
                .register_stellar_asset_contract_v2(Address::generate(&env))
                .address(),
            list: AllowlistClient::new(&env, &list),
            registry,
            env,
        }
    }

    fn attest(&self, severity: u32, flags: u32) {
        let hash = BytesN::from_array(&self.env, &[7; 32]);
        self.registry
            .attest(&self.asset, &severity, &flags, &hash, &MAX_PREIMAGE_VERSION);
    }

    fn at(&self, time: u64) {
        self.env.ledger().set_timestamp(time);
    }
}

#[test]
fn it_takes_both_a_listing_and_assay() {
    let w = World::new(&CUSTODY);
    // Neither, then Assay alone.
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::NotListed)));
    w.attest(0, 0);
    assert_eq!(w.list.try_assay_check(&w.asset), Ok(Ok(())));
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::NotListed)));

    w.list.list(&w.asset, &(NOW + DAY));
    assert_eq!(w.list.try_check(&w.asset), Ok(Ok(())));
}

#[test]
fn the_admin_cannot_list_what_assay_refuses() {
    let w = World::new(&CUSTODY);
    for (severity, flags, why) in [
        (None, 0, Refusal::Unattested),
        (Some(4), 0, Refusal::SeverityTooHigh),
        (Some(2), MECH_AUTH_REVOCABLE, Refusal::IssuerCanTakeIt),
    ] {
        if let Some(severity) = severity {
            w.attest(severity, flags);
        }
        assert_eq!(
            w.list.try_list(&w.asset, &(NOW + DAY)),
            Err(Ok(Error::AssetRefused))
        );
        assert_eq!(w.list.try_assay_check(&w.asset), Err(Ok(why)));
        assert_eq!(w.list.listed_until(&w.asset), None);
    }
}

#[test]
fn a_listing_does_not_protect_an_asset_that_turns_bad() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + DAY));
    w.attest(4, 0);
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::AssetRefused)));
    w.registry.revoke(&w.asset);
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::AssetRefused)));
}

#[test]
fn a_listing_runs_out_while_assay_still_agrees() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + DAY));
    w.at(NOW + DAY - 1);
    assert_eq!(w.list.try_check(&w.asset), Ok(Ok(())));
    w.at(NOW + DAY);
    assert_eq!(w.list.try_assay_check(&w.asset), Ok(Ok(())));
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::Expired)));
    // It can be renewed.
    w.list.list(&w.asset, &(NOW + 2 * DAY));
    assert_eq!(w.list.try_check(&w.asset), Ok(Ok(())));
}

#[test]
fn an_attestation_goes_stale_while_the_listing_still_runs() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + LONGEST_LISTING));
    w.at(NOW + WINDOW + 1);
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::AssetRefused)));
    assert_eq!(w.list.try_assay_check(&w.asset), Err(Ok(Refusal::Stale)));
}

#[test]
fn a_listing_lasts_at_most_thirty_days() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    for until in [0, NOW - 1, NOW, NOW + LONGEST_LISTING + 1, u64::MAX] {
        assert_eq!(
            w.list.try_list(&w.asset, &until),
            Err(Ok(Error::InvalidExpiry)),
            "{until}"
        );
    }
    w.list.list(&w.asset, &(NOW + LONGEST_LISTING));
}

#[test]
fn a_listing_can_be_withdrawn_when_the_registry_is_gone() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + DAY));
    w.env.as_contract(&w.list.address, || {
        let nowhere = Address::generate(&w.env);
        w.env.storage().instance().set(&Key::Registry, &nowhere);
    });
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::AssetRefused)));
    w.list.unlist(&w.asset);
    assert_eq!(w.list.try_check(&w.asset), Err(Ok(Error::NotListed)));
    assert_eq!(w.list.try_unlist(&w.asset), Err(Ok(Error::NotListed)));
}

/// `mock_all_auths` would let anyone do anything, so this signs as somebody else.
#[test]
fn only_the_admin_can_change_the_list() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + DAY));
    let until = NOW + 2 * DAY;
    let signed_by = |who: &Address| {
        let invoke = MockAuthInvoke {
            contract: &w.list.address,
            fn_name: "list",
            args: (&w.asset, until).into_val(&w.env),
            sub_invokes: &[],
        };
        w.env.mock_auths(&[MockAuth {
            address: who,
            invoke: &invoke,
        }]);
        w.list.try_list(&w.asset, &until).is_ok()
    };
    assert!(!signed_by(&Address::generate(&w.env)));
    assert_eq!(w.list.listed_until(&w.asset), Some(NOW + DAY));

    w.env.set_auths(&[]);
    assert!(w.list.try_unlist(&w.asset).is_err());
    assert_eq!(w.list.listed_until(&w.asset), Some(NOW + DAY));

    assert!(signed_by(&w.list.admin()));
    assert_eq!(w.list.listed_until(&w.asset), Some(until));
}

#[test]
fn an_entry_outlives_the_longest_listing() {
    let w = World::new(&CUSTODY);
    w.env.ledger().with_mut(|l| l.max_entry_ttl = 2 * KEEP);
    w.attest(0, 0);
    w.list.list(&w.asset, &(NOW + LONGEST_LISTING));
    let key = Key::Listed(w.asset.clone());
    let (entry, instance) = w.env.as_contract(&w.list.address, || {
        (
            w.env.storage().persistent().get_ttl(&key),
            w.env.storage().instance().get_ttl(),
        )
    });
    assert_eq!((entry, instance), (KEEP, KEEP));
    assert!(u64::from(KEEP) * 5 > LONGEST_LISTING);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn a_policy_that_makes_no_sense_is_refused_at_creation() {
    World::new(&Policy {
        max_age_secs: 0,
        ..CUSTODY
    });
}
