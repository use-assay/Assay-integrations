#![no_std]
//! A token vault that takes in only what Assay can vouch for.
//!
//! An example to read and adapt. It is not audited.
//!
//! Deposits are checked. **Withdrawals are not**: when an asset turns bad, or the
//! registry stops answering, the people already holding it must be able to leave.
//!
//! The registry and the policy are fixed when the vault is created, and there is
//! no admin. Nobody can loosen the policy later, and nobody can repair it either:
//! if the registry moves, this vault takes no more deposits.

use assay_guard::{require_safe, Policy, Refusal};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contractmeta, contracttype,
    token::TokenClient, Address, Env,
};

contractmeta!(
    key = "Description",
    val = "Example vault gated on Assay attestations. Not audited."
);

#[contracttype]
enum Key {
    Registry,
    Policy,
    /// Owner, then asset.
    Balance(Address, Address),
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    InvalidPolicy = 1,
    InvalidAmount = 2,
    /// Call `check` for the reason.
    AssetRefused = 3,
    InsufficientBalance = 4,
    Overflow = 5,
}

#[contractevent]
pub struct Deposited {
    #[topic]
    pub from: Address,
    #[topic]
    pub asset: Address,
    pub amount: i128,
}

#[contractevent]
pub struct Withdrawn {
    #[topic]
    pub to: Address,
    #[topic]
    pub asset: Address,
    pub amount: i128,
}

/// Ledgers in a day, at one every five seconds.
const DAY: u32 = 17_280;
/// Entries are kept 60 days past their last use, and topped up below 30.
const KEEP: u32 = 60 * DAY;
const TOP_UP_BELOW: u32 = 30 * DAY;

#[contract]
pub struct Vault;

#[contractimpl]
impl Vault {
    pub fn __constructor(env: Env, registry: Address, policy: Policy) -> Result<(), Error> {
        policy.validate().map_err(|_| Error::InvalidPolicy)?;
        env.storage().instance().set(&Key::Registry, &registry);
        env.storage().instance().set(&Key::Policy, &policy);
        Ok(())
    }

    /// Whether a deposit of `asset` would be accepted now, and if not, why.
    pub fn check(env: Env, asset: Address) -> Result<(), Refusal> {
        let store = env.storage().instance();
        let registry: Address = store.get(&Key::Registry).ok_or(Refusal::InvalidPolicy)?;
        let policy: Policy = store.get(&Key::Policy).ok_or(Refusal::InvalidPolicy)?;
        require_safe(&env, &registry, &asset, &policy).map(|_| ())
    }

    pub fn balance(env: Env, owner: Address, asset: Address) -> i128 {
        read(&env, &Key::Balance(owner, asset))
    }

    /// Moves `amount` of `asset` from `from` into the vault. Returns the new balance.
    pub fn deposit(env: Env, from: Address, asset: Address, amount: i128) -> Result<i128, Error> {
        from.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        // Before anything is called on the asset: a refused one never runs.
        Self::check(env.clone(), asset.clone()).map_err(|_| Error::AssetRefused)?;
        let key = Key::Balance(from.clone(), asset.clone());
        let updated = read(&env, &key)
            .checked_add(amount)
            .ok_or(Error::Overflow)?;
        write(&env, &key, updated);
        TokenClient::new(&env, &asset).transfer(&from, env.current_contract_address(), &amount);
        Deposited {
            from,
            asset,
            amount,
        }
        .publish(&env);
        Ok(updated)
    }

    /// Moves `amount` of `asset` back to its owner. Returns what is left.
    pub fn withdraw(env: Env, to: Address, asset: Address, amount: i128) -> Result<i128, Error> {
        to.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let key = Key::Balance(to.clone(), asset.clone());
        let held = read(&env, &key);
        if held < amount {
            return Err(Error::InsufficientBalance);
        }
        let updated = held.checked_sub(amount).ok_or(Error::Overflow)?;
        write(&env, &key, updated);
        TokenClient::new(&env, &asset).transfer(&env.current_contract_address(), &to, &amount);
        Withdrawn { to, asset, amount }.publish(&env);
        Ok(updated)
    }
}

fn read(env: &Env, key: &Key) -> i128 {
    env.storage().persistent().get(key).unwrap_or(0)
}

fn write(env: &Env, key: &Key, balance: i128) {
    env.storage().instance().extend_ttl(TOP_UP_BELOW, KEEP);
    if balance == 0 {
        env.storage().persistent().remove(key);
        return;
    }
    env.storage().persistent().set(key, &balance);
    env.storage()
        .persistent()
        .extend_ttl(key, TOP_UP_BELOW, KEEP);
}

#[cfg(test)]
mod test;
