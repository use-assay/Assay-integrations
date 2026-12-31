#![no_std]
//! The guard and nothing else, so that its cost and size can be measured.
//! `evidence/bare` is the same contract without it.

use assay_guard::{require_safe, Policy, Refusal};
use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct Probe;

#[contractimpl]
impl Probe {
    pub fn check(
        env: Env,
        registry: Address,
        asset: Address,
        max_severity: u32,
        max_age_secs: u64,
        refused_mechanics: u32,
    ) -> Result<(), Refusal> {
        let policy = Policy {
            max_severity,
            max_age_secs,
            refused_mechanics,
        };
        require_safe(&env, &registry, &asset, &policy).map(|_| ())
    }
}
