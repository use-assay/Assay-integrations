//! The example in the README, compiled and run.

#[path = "readme/vault.rs"]
mod vault;

use assay_guard::Refusal;
use assay_safety_registry::{SafetyRegistry, SafetyRegistryClient, MAX_PREIMAGE_VERSION};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, BytesN, Env};
use vault::{Vault, VaultClient};

#[test]
fn the_readme_shows_this_code() {
    let readme = include_str!("../../../README.md");
    assert!(readme.contains(include_str!("readme/vault.rs")));
}

#[test]
fn it_refuses_an_asset_until_someone_attests_it() {
    let env = Env::default();
    env.mock_all_auths();
    let registry = env.register(SafetyRegistry, ());
    let registry_client = SafetyRegistryClient::new(&env, &registry);
    registry_client.init(&Address::generate(&env));
    let asset = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let vault = VaultClient::new(&env, &env.register(Vault, (&registry,)));
    let from = Address::generate(&env);

    assert_eq!(
        vault.try_deposit(&from, &asset, &1),
        Err(Ok(Refusal::Unattested))
    );
    let hash = BytesN::from_array(&env, &[7; 32]);
    registry_client.attest(&asset, &0, &0, &hash, &MAX_PREIMAGE_VERSION);
    assert_eq!(vault.try_deposit(&from, &asset, &1), Ok(Ok(())));
}
