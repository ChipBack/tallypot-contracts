// Delete this line once every function here is written.
#![allow(unused_variables)]

use soroban_sdk::{Address, Env};

use crate::errors::Error;
use crate::types::OfficerChange;

pub fn propose_officer_change(
    env: &Env,
    officer: Address,
    group_id: u32,
    old: Address,
    new: Address,
) -> Result<(), Error> {
    todo!()
}

pub fn approve_officer_change(
    env: &Env,
    officer: Address,
    group_id: u32,
    proposer: Address,
    old: Address,
    new: Address,
) -> Result<(), Error> {
    todo!()
}

pub fn get_officer_change(
    env: &Env,
    group_id: u32,
    proposer: Address,
) -> Result<OfficerChange, Error> {
    todo!()
}
