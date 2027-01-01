#![no_std]
//! A list of approved assets, where an approval runs out and Assay can overrule it.
//!
//! An example to read and adapt. It is not audited.
//!
//! An asset passes `check` only if the admin has listed it, the listing has not run
//! out, **and** Assay can vouch for it right now. The admin cannot list an asset Assay
//! refuses, and a listing does not protect an asset that turns bad afterwards.
//!
//! Other contracts ask `check` before taking an asset **in**. They should not ask on
//! the way out, or an asset that turns bad traps whoever holds it.
//!
//! The admin, the registry and the policy are fixed when the contract is created. If
//! the admin's key is lost, every listing runs out within [`LONGEST_LISTING`] and
//! nothing passes after that.

use assay_guard::{require_safe, Policy, Refusal};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contractmeta, contracttype, Address, Env,
};

contractmeta!(
    key = "Description",
    val = "Example allowlist gated on Assay attestations. Not audited."
);

#[contracttype]
enum Key {
    Admin,
    Registry,
    Policy,
    /// When the listing of this asset runs out.
    Listed(Address),
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    InvalidPolicy = 1,
    /// Not in the future, or further off than [`LONGEST_LISTING`].
    InvalidExpiry = 2,
    /// Call `assay_check` for the reason.
    AssetRefused = 3,
    NotListed = 4,
    /// It was listed, and the time is up.
    Expired = 5,
    /// Cannot happen: the constructor sets the admin.
    NoAdmin = 6,
}

#[contractevent]
pub struct Listed {
    #[topic]
    pub asset: Address,
    pub until: u64,
}

#[contractevent]
pub struct Unlisted {
    #[topic]
    pub asset: Address,
}

/// The longest an approval can last, in seconds: 30 days.
pub const LONGEST_LISTING: u64 = 30 * 24 * 60 * 60;

/// Entries are kept 60 days, at one ledger every five seconds. That is longer than
/// any listing, so a listing cannot be archived while it still counts.
const KEEP: u32 = 60 * 17_280;

#[contract]
pub struct Allowlist;

#[contractimpl]
impl Allowlist {
    pub fn __constructor(
        env: Env,
        admin: Address,
        registry: Address,
        policy: Policy,
    ) -> Result<(), Error> {
        policy.validate().map_err(|_| Error::InvalidPolicy)?;
        let store = env.storage().instance();
        store.set(&Key::Admin, &admin);
        store.set(&Key::Registry, &registry);
        store.set(&Key::Policy, &policy);
        Ok(())
    }

    /// Approves `asset` until the time `until`, replacing any earlier listing.
    pub fn list(env: Env, asset: Address, until: u64) -> Result<(), Error> {
        Self::admin(env.clone())?.require_auth();
        let now = env.ledger().timestamp();
        if until <= now || until - now > LONGEST_LISTING {
            return Err(Error::InvalidExpiry);
        }
        Self::assay_check(env.clone(), asset.clone()).map_err(|_| Error::AssetRefused)?;
        let key = Key::Listed(asset.clone());
        env.storage().persistent().set(&key, &until);
        env.storage().persistent().extend_ttl(&key, KEEP, KEEP);
        env.storage().instance().extend_ttl(KEEP, KEEP);
        Listed { asset, until }.publish(&env);
        Ok(())
    }

    /// Withdraws an approval. Assay is not asked, so this works when it is down.
    pub fn unlist(env: Env, asset: Address) -> Result<(), Error> {
        Self::admin(env.clone())?.require_auth();
        let key = Key::Listed(asset.clone());
        if !env.storage().persistent().has(&key) {
            return Err(Error::NotListed);
        }
        env.storage().persistent().remove(&key);
        Unlisted { asset }.publish(&env);
        Ok(())
    }

    /// Whether `asset` may be taken in now. This is the call for other contracts.
    pub fn check(env: Env, asset: Address) -> Result<(), Error> {
        let until: u64 = env
            .storage()
            .persistent()
            .get(&Key::Listed(asset.clone()))
            .ok_or(Error::NotListed)?;
        if env.ledger().timestamp() >= until {
            return Err(Error::Expired);
        }
        Self::assay_check(env, asset).map_err(|_| Error::AssetRefused)
    }

    /// What Assay alone says about `asset`, listed or not, and if it refuses, why.
    pub fn assay_check(env: Env, asset: Address) -> Result<(), Refusal> {
        let store = env.storage().instance();
        let registry: Address = store.get(&Key::Registry).ok_or(Refusal::InvalidPolicy)?;
        let policy: Policy = store.get(&Key::Policy).ok_or(Refusal::InvalidPolicy)?;
        require_safe(&env, &registry, &asset, &policy).map(|_| ())
    }

    /// When the listing runs out, or ran out. None if there is no listing.
    pub fn listed_until(env: Env, asset: Address) -> Option<u64> {
        env.storage().persistent().get(&Key::Listed(asset))
    }

    pub fn admin(env: Env) -> Result<Address, Error> {
        env.storage()
            .instance()
            .get(&Key::Admin)
            .ok_or(Error::NoAdmin)
    }
}

#[cfg(test)]
mod test;
