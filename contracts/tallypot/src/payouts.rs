// Delete this line once every function here is written.
#![allow(unused_variables)]

use soroban_sdk::{Address, Env, String};

use crate::errors::Error;
use crate::types::Payout;

pub fn request_payout(
    env: &Env,
    officer: Address,
    collection_id: u32,
    payee: Address,
    amount: i128,
    note: String,
) -> Result<u32, Error> {
    todo!()
}

pub fn approve_payout(env: &Env, officer: Address, payout_id: u32) -> Result<(), Error> {
    todo!()
}

pub fn cancel_payout(env: &Env, payout_id: u32) -> Result<(), Error> {
    todo!()
}

pub fn get_payout(env: &Env, payout_id: u32) -> Result<Payout, Error> {
    todo!()
}
