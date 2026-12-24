#![no_std]
//! Tallypot: all-or-nothing group collections.
//!
//! Members pay toward a target. If it is reached, two officers can spend the
//! money. If it is not, every payer gets their money back.
//!
//! An approved payout waits before it is paid. During the wait any payer can chip
//! back: take their share of what is left and leave. If the payers still in no longer
//! add up to the target, the collection closes and the rest goes back to them.

use soroban_sdk::{contract, contractimpl, Address, Env, String, Vec};

mod collections;
pub mod errors;
pub mod events;
mod groups;
mod officers;
mod payouts;
pub mod storage;
#[cfg(test)]
mod test;
pub mod types;

use errors::Error;
use types::{
    CollectionInfo, Group, MemberPayment, OfficerChange, Payout, PayoutStatus, MAX_NOTICE,
};

#[contract]
pub struct Tallypot;

#[contractimpl]
impl Tallypot {
    /// `min_notice` is the shortest payout wait, in seconds, that a collection on
    /// this deployment can have.
    pub fn __constructor(env: Env, min_notice: u64) -> Result<(), Error> {
        if min_notice == 0 || min_notice > MAX_NOTICE {
            return Err(Error::BadNotice);
        }
        storage::save_min_notice(&env, min_notice);
        Ok(())
    }

    pub fn get_min_notice(env: Env) -> u64 {
        storage::min_notice(&env)
    }

    /// Creates a group and returns its ID. `creator` must be one of the officers.
    pub fn create_group(
        env: Env,
        creator: Address,
        name: String,
        token: Address,
        officers: Vec<Address>,
    ) -> Result<u32, Error> {
        groups::create_group(&env, creator, name, token, officers)
    }

    /// Adds members. Addresses that are already members are skipped.
    pub fn add_members(
        env: Env,
        officer: Address,
        group_id: u32,
        addresses: Vec<Address>,
    ) -> Result<(), Error> {
        groups::add_members(&env, officer, group_id, addresses)
    }

    pub fn get_group(env: Env, group_id: u32) -> Result<Group, Error> {
        groups::get_group(&env, group_id)
    }

    pub fn is_member(env: Env, group_id: u32, address: Address) -> bool {
        groups::is_member(&env, group_id, address)
    }

    /// Returns up to `limit` members, starting at position `start`.
    pub fn get_members(
        env: Env,
        group_id: u32,
        start: u32,
        limit: u32,
    ) -> Result<Vec<Address>, Error> {
        groups::get_members(&env, group_id, start, limit)
    }

    /// Opens a collection and returns its ID. `notice` is how many seconds an approved
    /// payout must wait, and cannot be changed later.
    #[allow(clippy::too_many_arguments)]
    pub fn open_collection(
        env: Env,
        officer: Address,
        group_id: u32,
        title: String,
        amount: i128,
        target: i128,
        deadline: u64,
        notice: u64,
    ) -> Result<u32, Error> {
        collections::open_collection(
            &env, officer, group_id, title, amount, target, deadline, notice,
        )
    }

    /// Pays the collection's fixed amount.
    pub fn pay(env: Env, member: Address, collection_id: u32) -> Result<(), Error> {
        collections::pay(&env, member, collection_id)
    }

    /// Returns a payer's money from a failed collection, or their share of what is left
    /// in a closed one. Anyone can call it, because the money can only go to the payer.
    pub fn refund(env: Env, collection_id: u32, member: Address) -> Result<(), Error> {
        collections::refund(&env, collection_id, member)
    }

    /// Takes back the member's share of what is left, and returns it. Works only while
    /// an approved payout has not been paid, or once the collection is closed. The member
    /// cannot pay in again. Closes the collection if the payers still in no longer add up
    /// to the target.
    pub fn chip_back(env: Env, member: Address, collection_id: u32) -> Result<i128, Error> {
        collections::chip_back(&env, member, collection_id)
    }

    pub fn get_collection(env: Env, collection_id: u32) -> Result<CollectionInfo, Error> {
        collections::get_collection(&env, collection_id)
    }

    /// Returns who has paid, was refunded or left, in member order.
    pub fn get_payments(
        env: Env,
        collection_id: u32,
        start: u32,
        limit: u32,
    ) -> Result<Vec<MemberPayment>, Error> {
        collections::get_payments(&env, collection_id, start, limit)
    }

    /// Asks to spend from a funded collection and returns the payout ID.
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

    /// Approves a payout, which starts its wait. The approver can be neither the officer
    /// who requested it nor the payee.
    pub fn approve_payout(env: Env, officer: Address, payout_id: u32) -> Result<(), Error> {
        payouts::approve_payout(&env, officer, payout_id)
    }

    /// Pays an approved payout once its wait is over. Anyone can call it. Returns
    /// `Failed` if the collection is closed, if too little money is left, or if either
    /// officer was replaced.
    pub fn execute_payout(env: Env, payout_id: u32) -> Result<PayoutStatus, Error> {
        payouts::execute_payout(&env, payout_id)
    }

    /// Cancels a payout that has not been paid. Only the officer who requested it can.
    pub fn cancel_payout(env: Env, payout_id: u32) -> Result<(), Error> {
        payouts::cancel_payout(&env, payout_id)
    }

    pub fn get_payout(env: Env, payout_id: u32) -> Result<Payout, Error> {
        payouts::get_payout(&env, payout_id)
    }

    /// Proposes replacing officer `old` with `new`.
    pub fn propose_officer_change(
        env: Env,
        officer: Address,
        group_id: u32,
        old: Address,
        new: Address,
    ) -> Result<(), Error> {
        officers::propose_officer_change(&env, officer, group_id, old, new)
    }

    /// Approves the change that `proposer` proposed. `old` and `new` must match it.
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

    pub fn get_officer_change(
        env: Env,
        group_id: u32,
        proposer: Address,
    ) -> Result<OfficerChange, Error> {
        officers::get_officer_change(&env, group_id, proposer)
    }
}
