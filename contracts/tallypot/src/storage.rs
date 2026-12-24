//! Shared storage helpers. Every save also extends the entry's lifetime.

use soroban_sdk::{Address, Env, IntoVal, TryFromVal, Val};

use crate::errors::Error;
use crate::types::{
    Collection, CollectionStatus, DataKey, Group, OfficerChange, Payment, Payout, MAX_NOTICE,
    TTL_EXTEND_TO, TTL_THRESHOLD,
};

fn get<T: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<T> {
    env.storage().persistent().get(key)
}

fn save<T: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &T) {
    let storage = env.storage().persistent();
    storage.set(key, value);
    storage.extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

/// Call this in every function that writes.
pub fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn take_id(env: &Env, key: &DataKey) -> u32 {
    let id: u32 = env.storage().instance().get(key).unwrap_or(0);
    env.storage().instance().set(key, &(id + 1));
    id
}

pub fn min_notice(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::MinNotice)
        .unwrap_or(MAX_NOTICE)
}

pub fn save_min_notice(env: &Env, min_notice: u64) {
    env.storage()
        .instance()
        .set(&DataKey::MinNotice, &min_notice);
}

/// Returns the next free group ID and marks it as used. IDs start at 0.
pub fn take_group_id(env: &Env) -> u32 {
    take_id(env, &DataKey::NextGroupId)
}

/// Returns the next free collection ID and marks it as used.
pub fn take_collection_id(env: &Env) -> u32 {
    take_id(env, &DataKey::NextCollectionId)
}

/// Returns the next free payout ID and marks it as used.
pub fn take_payout_id(env: &Env) -> u32 {
    take_id(env, &DataKey::NextPayoutId)
}

pub fn load_group(env: &Env, group_id: u32) -> Result<Group, Error> {
    get(env, &DataKey::Group(group_id)).ok_or(Error::GroupNotFound)
}

pub fn save_group(env: &Env, group_id: u32, group: &Group) {
    save(env, &DataKey::Group(group_id), group);
}

pub fn is_member(env: &Env, group_id: u32, address: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Member(group_id, address.clone()))
}

/// Records a member at `index`. The caller updates `member_count`.
pub fn save_member(env: &Env, group_id: u32, index: u32, address: &Address) {
    save(env, &DataKey::Member(group_id, address.clone()), &true);
    save(env, &DataKey::MemberAt(group_id, index), address);
}

pub fn member_at(env: &Env, group_id: u32, index: u32) -> Option<Address> {
    get(env, &DataKey::MemberAt(group_id, index))
}

pub fn load_collection(env: &Env, collection_id: u32) -> Result<Collection, Error> {
    get(env, &DataKey::Collection(collection_id)).ok_or(Error::CollectionNotFound)
}

pub fn save_collection(env: &Env, collection_id: u32, collection: &Collection) {
    save(env, &DataKey::Collection(collection_id), collection);
}

pub fn get_payment(env: &Env, collection_id: u32, member: &Address) -> Option<Payment> {
    get(env, &DataKey::Payment(collection_id, member.clone()))
}

pub fn save_payment(env: &Env, collection_id: u32, member: &Address, payment: &Payment) {
    save(
        env,
        &DataKey::Payment(collection_id, member.clone()),
        payment,
    );
}

pub fn load_payout(env: &Env, payout_id: u32) -> Result<Payout, Error> {
    get(env, &DataKey::Payout(payout_id)).ok_or(Error::PayoutNotFound)
}

pub fn save_payout(env: &Env, payout_id: u32, payout: &Payout) {
    save(env, &DataKey::Payout(payout_id), payout);
}

pub fn load_officer_change(
    env: &Env,
    group_id: u32,
    proposer: &Address,
) -> Result<OfficerChange, Error> {
    get(env, &DataKey::OfficerChange(group_id, proposer.clone())).ok_or(Error::ProposalNotFound)
}

pub fn save_officer_change(env: &Env, group_id: u32, proposer: &Address, change: &OfficerChange) {
    save(
        env,
        &DataKey::OfficerChange(group_id, proposer.clone()),
        change,
    );
}

pub fn remove_officer_change(env: &Env, group_id: u32, proposer: &Address) {
    env.storage()
        .persistent()
        .remove(&DataKey::OfficerChange(group_id, proposer.clone()));
}

/// Checks the signature, then that `who` is an officer of the group.
pub fn require_officer(group: &Group, who: &Address) -> Result<(), Error> {
    who.require_auth();
    if group.officers.contains(who) {
        Ok(())
    } else {
        Err(Error::NotOfficer)
    }
}

/// How many payers have not got their share back.
pub fn still_in(collection: &Collection) -> i128 {
    collection.total / collection.amount - i128::from(collection.left)
}

/// `total` and `left` never go down, and failed and closed collections take no
/// payments. So a funded collection can only become closed, and failed and closed
/// are final.
///
/// Closing counts payments, not the balance: honest spending lowers the balance too.
pub fn status(env: &Env, collection: &Collection) -> CollectionStatus {
    if collection.total >= collection.target {
        if still_in(collection) * collection.amount >= collection.target {
            CollectionStatus::Funded
        } else {
            CollectionStatus::Closed
        }
    } else if env.ledger().timestamp() <= collection.deadline {
        CollectionStatus::Open
    } else {
        CollectionStatus::Failed
    }
}

pub fn require_funded(env: &Env, collection: &Collection) -> Result<(), Error> {
    match status(env, collection) {
        CollectionStatus::Funded => Ok(()),
        CollectionStatus::Closed => Err(Error::CollectionClosed),
        CollectionStatus::Open | CollectionStatus::Failed => Err(Error::NotFunded),
    }
}

/// True while an approved payout has not been paid or run out of time. In a funded
/// collection, members can chip back only then, and no second payout can be approved.
pub fn has_live_payout(env: &Env, collection: &Collection) -> Result<bool, Error> {
    match collection.approved_payout {
        Some(id) => Ok(env.ledger().timestamp() <= load_payout(env, id)?.expires_at),
        None => Ok(false),
    }
}
