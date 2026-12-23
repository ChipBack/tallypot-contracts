#![no_std]

#[cfg(test)]
extern crate std;

use soroban_sdk::{contract, contractimpl, Address, Env, String, Vec};

mod collections;
pub mod errors;
pub mod events;
mod groups;
mod officers;
mod payouts;
pub mod storage;
pub mod types;

#[cfg(test)]
mod test;

use errors::Error;
use types::{CollectionView, Group, OfficerChange, Payout};

#[contract]
pub struct Tallypot;

#[contractimpl]
impl Tallypot {
    pub fn create_group(
        env: Env,
        creator: Address,
        name: String,
        token: Address,
        officers: Vec<Address>,
    ) -> Result<u32, Error> {
        groups::create_group(&env, creator, name, token, officers)
    }

    pub fn add_members(
        env: Env,
        officer: Address,
        group_id: u32,
        addresses: Vec<Address>,
    ) -> Result<(), Error> {
        groups::add_members(&env, officer, group_id, addresses)
    }

    pub fn open_collection(
        env: Env,
        officer: Address,
        group_id: u32,
        title: String,
        amount: i128,
        target: i128,
        deadline: u64,
    ) -> Result<u32, Error> {
        collections::open_collection(&env, officer, group_id, title, amount, target, deadline)
    }

    pub fn pay(env: Env, member: Address, collection_id: u32) -> Result<(), Error> {
        collections::pay(&env, member, collection_id)
    }

    pub fn refund(env: Env, collection_id: u32, member: Address) -> Result<(), Error> {
        collections::refund(&env, collection_id, member)
    }

    pub fn request_payout(
        env: Env,
        officer: Address,
        collection_id: u32,
        payee: Address,
        amount: i128,
        note: String,
    ) -> Result<u32, Error> {
        payouts::request_payout(&env, officer, collection_id, payee, amount, note)
    }

    pub fn approve_payout(env: Env, officer: Address, payout_id: u32) -> Result<(), Error> {
        payouts::approve_payout(&env, officer, payout_id)
    }

    pub fn cancel_payout(env: Env, payout_id: u32) -> Result<(), Error> {
        payouts::cancel_payout(&env, payout_id)
    }

    pub fn propose_officer_change(
        env: Env,
        officer: Address,
        group_id: u32,
        old: Address,
        new: Address,
    ) -> Result<(), Error> {
        officers::propose_officer_change(&env, officer, group_id, old, new)
    }

    pub fn approve_officer_change(
        env: Env,
        officer: Address,
        group_id: u32,
        proposer: Address,
        old: Address,
        new: Address,
    ) -> Result<(), Error> {
        officers::approve_officer_change(&env, officer, group_id, proposer, old, new)
    }

    pub fn get_group(env: Env, group_id: u32) -> Result<Group, Error> {
        storage::load_group(&env, group_id)
    }

    pub fn is_member(env: Env, group_id: u32, address: Address) -> bool {
        storage::is_member(&env, group_id, &address)
    }

    pub fn get_members(
        env: Env,
        group_id: u32,
        start: u32,
        limit: u32,
    ) -> Result<Vec<Address>, Error> {
        groups::get_members(&env, group_id, start, limit)
    }

    pub fn get_collection(env: Env, collection_id: u32) -> Result<CollectionView, Error> {
        collections::get_collection(&env, collection_id)
    }

    /// One `(member, paid_at, refunded)` row per group member, paid or not.
    pub fn get_payments(
        env: Env,
        collection_id: u32,
        start: u32,
        limit: u32,
    ) -> Result<Vec<(Address, Option<u64>, bool)>, Error> {
        collections::get_payments(&env, collection_id, start, limit)
    }

    pub fn get_payout(env: Env, payout_id: u32) -> Result<Payout, Error> {
        payouts::get_payout(&env, payout_id)
    }

    pub fn get_officer_change(
        env: Env,
        group_id: u32,
        proposer: Address,
    ) -> Result<OfficerChange, Error> {
        officers::get_officer_change(&env, group_id, proposer)
    }
}
