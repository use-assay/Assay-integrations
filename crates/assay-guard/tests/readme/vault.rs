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
            refused_mechanics: assay_gate::MECH_AUTH_REVOCABLE
                | assay_gate::MECH_CLAWBACK_ENABLED,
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
