// Delete this line once every function here is written.
#![allow(unused_variables)]

use soroban_sdk::{Address, Env, String, Vec};

use crate::errors::Error;
use crate::types::{CollectionInfo, MemberPayment};

pub fn open_collection(
    env: &Env,
    officer: Address,
    group_id: u32,
    title: String,
    amount: i128,
    target: i128,
    deadline: u64,
) -> Result<u32, Error> {
    todo!()
}

pub fn pay(env: &Env, member: Address, collection_id: u32) -> Result<(), Error> {
    todo!()
}

pub fn refund(env: &Env, collection_id: u32, member: Address) -> Result<(), Error> {
    todo!()
}

pub fn get_collection(env: &Env, collection_id: u32) -> Result<CollectionInfo, Error> {
    todo!()
}

pub fn get_payments(
    env: &Env,
    collection_id: u32,
    start: u32,
    limit: u32,
) -> Result<Vec<MemberPayment>, Error> {
    todo!()
}
