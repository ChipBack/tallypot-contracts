use soroban_sdk::{Address, Env, IntoVal, TryFromVal, Val};

use crate::errors::Error;
use crate::types::{
    Collection, CollectionStatus, DataKey, Group, OfficerChange, Payment, Payout, TTL_EXTEND_TO,
    TTL_THRESHOLD,
};

fn save<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    let persistent = env.storage().persistent();
    persistent.set(key, value);
    persistent.extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND_TO);
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn load<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    env.storage().persistent().get(key)
}

/// Returns the id stored under `counter` and advances it. Ids start at 1.
pub fn next_id(env: &Env, counter: &DataKey) -> u32 {
    let instance = env.storage().instance();
    let id: u32 = instance.get(counter).unwrap_or(1);
    instance.set(counter, &(id + 1));
    instance.extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
    id
}

pub fn load_group(env: &Env, group_id: u32) -> Result<Group, Error> {
    load(env, &DataKey::Group(group_id)).ok_or(Error::GroupNotFound)
}

pub fn save_group(env: &Env, group_id: u32, group: &Group) {
    save(env, &DataKey::Group(group_id), group);
}

pub fn is_member(env: &Env, group_id: u32, address: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Member(group_id, address.clone()))
}

pub fn save_member(env: &Env, group_id: u32, index: u32, address: &Address) {
    save(env, &DataKey::Member(group_id, address.clone()), &true);
    save(env, &DataKey::MemberAt(group_id, index), address);
}

pub fn load_member_at(env: &Env, group_id: u32, index: u32) -> Option<Address> {
    load(env, &DataKey::MemberAt(group_id, index))
}

pub fn load_collection(env: &Env, collection_id: u32) -> Result<Collection, Error> {
    load(env, &DataKey::Collection(collection_id)).ok_or(Error::CollectionNotFound)
}

pub fn save_collection(env: &Env, collection_id: u32, collection: &Collection) {
    save(env, &DataKey::Collection(collection_id), collection);
}

pub fn load_payment(env: &Env, collection_id: u32, member: &Address) -> Option<Payment> {
    load(env, &DataKey::Payment(collection_id, member.clone()))
}

pub fn save_payment(env: &Env, collection_id: u32, member: &Address, payment: &Payment) {
    save(
        env,
        &DataKey::Payment(collection_id, member.clone()),
        payment,
    );
}

pub fn load_payout(env: &Env, payout_id: u32) -> Result<Payout, Error> {
    load(env, &DataKey::Payout(payout_id)).ok_or(Error::PayoutNotFound)
}

pub fn save_payout(env: &Env, payout_id: u32, payout: &Payout) {
    save(env, &DataKey::Payout(payout_id), payout);
}

pub fn load_officer_change(
    env: &Env,
    group_id: u32,
    proposer: &Address,
) -> Result<OfficerChange, Error> {
    load(env, &DataKey::OfficerChange(group_id, proposer.clone())).ok_or(Error::ProposalNotFound)
}

pub fn save_officer_change(env: &Env, group_id: u32, proposer: &Address, change: &OfficerChange) {
    save(
        env,
        &DataKey::OfficerChange(group_id, proposer.clone()),
        change,
    );
}

pub fn delete_officer_change(env: &Env, group_id: u32, proposer: &Address) {
    env.storage()
        .persistent()
        .remove(&DataKey::OfficerChange(group_id, proposer.clone()));
}

pub fn require_officer(group: &Group, who: &Address) -> Result<(), Error> {
    who.require_auth();
    if !group.officers.contains(who) {
        return Err(Error::NotOfficer);
    }
    Ok(())
}

pub fn status(env: &Env, collection: &Collection) -> CollectionStatus {
    if collection.total >= collection.target {
        CollectionStatus::Funded
    } else if env.ledger().timestamp() <= collection.deadline {
        CollectionStatus::Open
    } else {
        CollectionStatus::Failed
    }
}
