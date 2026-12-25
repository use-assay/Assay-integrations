//! The vault with real Stellar Asset Contracts and the real registry.

extern crate std;

use super::*;
use assay_gate::{MECH_AUTH_REVOCABLE, MECH_CLAWBACK_ENABLED};
use assay_safety_registry::{SafetyRegistry, SafetyRegistryClient, MAX_PREIMAGE_VERSION};
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
use soroban_sdk::testutils::{Address as _, IssuerFlags, Ledger, StellarAssetContract};
use soroban_sdk::token::StellarAssetClient;
use soroban_sdk::BytesN;

const WINDOW: u64 = 24 * 60 * 60;
const CUSTODY: Policy = Policy {
    max_severity: 2,
    max_age_secs: WINDOW,
    refused_mechanics: MECH_AUTH_REVOCABLE | MECH_CLAWBACK_ENABLED,
};

struct World {
    env: Env,
    registry: SafetyRegistryClient<'static>,
    vault: VaultClient<'static>,
    asset: Address,
    issuer: StellarAssetContract,
}

impl World {
    fn new(policy: &Policy) -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(1_800_000_000);
        let registry = SafetyRegistryClient::new(&env, &env.register(SafetyRegistry, ()));
        registry.init(&Address::generate(&env));
        let vault = VaultClient::new(
            &env,
            &env.register(Vault, (&registry.address, policy.clone())),
        );
        let issuer = env.register_stellar_asset_contract_v2(Address::generate(&env));
        World {
            asset: issuer.address(),
            env,
            registry,
            vault,
            issuer,
        }
    }

    fn attest(&self, severity: u32, flags: u32) {
        let hash = BytesN::from_array(&self.env, &[7; 32]);
        self.registry
            .attest(&self.asset, &severity, &flags, &hash, &MAX_PREIMAGE_VERSION);
    }

    /// A new holder of 1000.
    fn holder(&self) -> Address {
        let holder = Address::generate(&self.env);
        StellarAssetClient::new(&self.env, &self.asset).mint(&holder, &1000);
        holder
    }

    fn tokens(&self, who: &Address) -> i128 {
        TokenClient::new(&self.env, &self.asset).balance(who)
    }
}

#[test]
fn tokens_go_in_and_come_back() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();

    assert_eq!(w.vault.deposit(&ada, &w.asset, &600), 600);
    assert_eq!((w.tokens(&ada), w.tokens(&w.vault.address)), (400, 600));
    assert_eq!(w.vault.withdraw(&ada, &w.asset, &600), 0);
    assert_eq!((w.tokens(&ada), w.tokens(&w.vault.address)), (1000, 0));
}

#[test]
fn nothing_can_be_withdrawn_twice() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let (ada, eve) = (w.holder(), w.holder());
    w.vault.deposit(&ada, &w.asset, &600);
    w.vault.deposit(&eve, &w.asset, &600);
    w.vault.withdraw(&eve, &w.asset, &600);

    // Ada's 600 are still there to be taken.
    assert_eq!(
        w.vault.try_withdraw(&eve, &w.asset, &600),
        Err(Ok(Error::InsufficientBalance))
    );
    assert_eq!(w.vault.balance(&eve, &w.asset), 0);
}

#[test]
fn a_balance_is_kept_for_sixty_days_after_its_last_use() {
    let w = World::new(&CUSTODY);
    w.env.ledger().with_mut(|l| l.max_entry_ttl = 2 * KEEP);
    w.attest(0, 0);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &1);
    let key = Key::Balance(ada, w.asset.clone());
    let (balance, instance) = w.env.as_contract(&w.vault.address, || {
        (
            w.env.storage().persistent().get_ttl(&key),
            w.env.storage().instance().get_ttl(),
        )
    });
    assert_eq!((balance, instance), (KEEP, KEEP));
}

#[test]
fn a_refused_asset_moves_nothing_and_check_says_why() {
    let w = World::new(&CUSTODY);
    let ada = w.holder();
    assert_eq!(w.vault.try_check(&w.asset), Err(Ok(Refusal::Unattested)));
    assert_eq!(
        w.vault.try_deposit(&ada, &w.asset, &600),
        Err(Ok(Error::AssetRefused))
    );
    w.attest(3, MECH_CLAWBACK_ENABLED);
    assert_eq!(
        w.vault.try_check(&w.asset),
        Err(Ok(Refusal::SeverityTooHigh))
    );
    assert_eq!((w.tokens(&ada), w.tokens(&w.vault.address)), (1000, 0));
    assert_eq!(w.vault.balance(&ada, &w.asset), 0);
}

/// The reason withdrawals are not checked.
#[test]
fn holders_can_leave_after_the_asset_is_refused() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &600);

    // Downgraded, then revoked, then the registry itself is unusable.
    w.attest(4, 0);
    assert_eq!(w.vault.withdraw(&ada, &w.asset, &100), 500);
    w.registry.revoke(&w.asset);
    assert_eq!(w.vault.withdraw(&ada, &w.asset, &100), 400);
    w.env.as_contract(&w.vault.address, || {
        let nowhere = Address::generate(&w.env);
        w.env.storage().instance().set(&Key::Registry, &nowhere);
    });
    assert_eq!(
        w.vault.try_check(&w.asset),
        Err(Ok(Refusal::RegistryUnavailable))
    );
    assert_eq!(w.vault.withdraw(&ada, &w.asset, &400), 0);
    assert_eq!(w.tokens(&ada), 1000);
}

#[test]
fn deposits_stop_when_the_attestation_expires() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &1);
    w.env.ledger().with_mut(|l| l.timestamp += WINDOW + 1);
    assert_eq!(
        w.vault.try_deposit(&ada, &w.asset, &1),
        Err(Ok(Error::AssetRefused))
    );
    assert_eq!(w.vault.try_check(&w.asset), Err(Ok(Refusal::Stale)));
}

#[test]
fn one_holder_cannot_take_from_another() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let (ada, eve) = (w.holder(), w.holder());
    w.vault.deposit(&ada, &w.asset, &600);
    w.vault.deposit(&eve, &w.asset, &10);
    assert_eq!(
        w.vault.try_withdraw(&eve, &w.asset, &11),
        Err(Ok(Error::InsufficientBalance))
    );
    assert_eq!(w.vault.balance(&ada, &w.asset), 600);

    w.env.set_auths(&[]);
    assert!(w.vault.try_withdraw(&ada, &w.asset, &600).is_err());
    assert!(w.vault.try_deposit(&ada, &w.asset, &1).is_err());
    assert_eq!(w.tokens(&w.vault.address), 610);
}

#[test]
fn balances_of_different_assets_are_separate() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &600);
    let other = w
        .env
        .register_stellar_asset_contract_v2(Address::generate(&w.env))
        .address();
    assert_eq!(
        w.vault.try_withdraw(&ada, &other, &1),
        Err(Ok(Error::InsufficientBalance))
    );
}

#[test]
fn amounts_must_be_positive() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &5);
    for amount in [0, -1, i128::MIN] {
        assert_eq!(
            w.vault.try_deposit(&ada, &w.asset, &amount),
            Err(Ok(Error::InvalidAmount))
        );
        assert_eq!(
            w.vault.try_withdraw(&ada, &w.asset, &amount),
            Err(Ok(Error::InvalidAmount))
        );
    }
}

#[test]
fn a_deposit_that_cannot_be_paid_leaves_no_balance() {
    let w = World::new(&CUSTODY);
    w.attest(0, 0);
    let ada = w.holder();
    assert!(w.vault.try_deposit(&ada, &w.asset, &1001).is_err());
    assert_eq!(w.vault.balance(&ada, &w.asset), 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn a_vault_cannot_be_created_with_a_policy_that_makes_no_sense() {
    World::new(&Policy {
        max_age_secs: 0,
        ..CUSTODY
    });
}

/// Not a defence: what the custody policy is there to avoid. This vault accepts
/// an asset its issuer can claw back, and the issuer does.
#[test]
fn a_loose_policy_lets_the_issuer_empty_the_vault() {
    let w = World::new(&Policy {
        max_severity: 3,
        refused_mechanics: 0,
        ..CUSTODY
    });
    // Clawback applies to a balance only if it was on when the balance opened.
    w.issuer.issuer().set_flag(IssuerFlags::RevocableFlag);
    w.issuer.issuer().set_flag(IssuerFlags::ClawbackEnabledFlag);
    w.attest(3, MECH_AUTH_REVOCABLE | MECH_CLAWBACK_ENABLED);
    let ada = w.holder();
    w.vault.deposit(&ada, &w.asset, &600);

    StellarAssetClient::new(&w.env, &w.asset).clawback(&w.vault.address, &600);

    // The vault still says 600, and cannot pay it.
    assert_eq!(w.vault.balance(&ada, &w.asset), 600);
    assert_eq!(w.tokens(&w.vault.address), 0);
    assert!(w.vault.try_withdraw(&ada, &w.asset, &600).is_err());
}
