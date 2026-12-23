// Delete this line once every function here is written.
#![allow(unused_variables)]

use soroban_sdk::{Address, Env, String, Vec};

use crate::errors::Error;
use crate::types::Group;

pub fn create_group(
    env: &Env,
    creator: Address,
    name: String,
    token: Address,
    officers: Vec<Address>,
) -> Result<u32, Error> {
    todo!()
}

pub fn add_members(
    env: &Env,
    officer: Address,
    group_id: u32,
    addresses: Vec<Address>,
) -> Result<(), Error> {
    todo!()
}

pub fn get_group(env: &Env, group_id: u32) -> Result<Group, Error> {
    todo!()
}

pub fn is_member(env: &Env, group_id: u32, address: Address) -> bool {
    todo!()
}

pub fn get_members(
    env: &Env,
    group_id: u32,
    start: u32,
    limit: u32,
) -> Result<Vec<Address>, Error> {
    todo!()
}
