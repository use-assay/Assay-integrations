#![no_std]
//! `evidence/gated` without the guard. See there.

use soroban_sdk::{contract, contracterror, contractimpl, Address, Env};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Refusal {
    InvalidPolicy = 1,
}

#[contract]
pub struct Probe;

#[contractimpl]
impl Probe {
    pub fn check(
        _env: Env,
        registry: Address,
        asset: Address,
        _max_severity: u32,
        max_age_secs: u64,
        _refused_mechanics: u32,
    ) -> Result<(), Refusal> {
        // Uses its arguments, so the compiler cannot drop their decoding.
        if max_age_secs == 0 || registry == asset {
            return Err(Refusal::InvalidPolicy);
        }
        Ok(())
    }
}
