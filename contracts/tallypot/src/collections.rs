use soroban_sdk::{token::TokenClient, Address, Env, String, Vec};

use crate::errors::Error;
use crate::events::{CollectionOpened, Paid, Refunded};
use crate::groups;
use crate::storage;
use crate::types::{
    Collection, CollectionStatus, CollectionView, DataKey, Payment, MAX_DURATION, MAX_TEXT,
};

pub fn open_collection(
    env: &Env,
    officer: Address,
    group_id: u32,
    title: String,
    amount: i128,
    target: i128,
    deadline: u64,
) -> Result<u32, Error> {
    let group = storage::load_group(env, group_id)?;
    storage::require_officer(&group, &officer)?;
    if title.len() > MAX_TEXT {
        return Err(Error::TooLong);
    }
    if amount <= 0 || target < amount {
        return Err(Error::BadAmount);
    }
    let now = env.ledger().timestamp();
    if deadline <= now || deadline > now + MAX_DURATION {
        return Err(Error::BadDeadline);
    }

    let collection_id = storage::next_id(env, &DataKey::NextCollectionId);
    storage::save_collection(
        env,
        collection_id,
        &Collection {
            group_id,
            title: title.clone(),
            amount,
            target,
            deadline,
            total: 0,
            balance: 0,
        },
    );
    CollectionOpened {
        group_id,
        collection_id,
        title,
        amount,
        target,
        deadline,
    }
    .publish(env);
    Ok(collection_id)
}

pub fn pay(env: &Env, member: Address, collection_id: u32) -> Result<(), Error> {
    member.require_auth();
    let mut collection = storage::load_collection(env, collection_id)?;
    if !storage::is_member(env, collection.group_id, &member) {
        return Err(Error::NotMember);
    }
    if storage::status(env, &collection) == CollectionStatus::Failed {
        return Err(Error::CollectionClosed);
    }
    if storage::load_payment(env, collection_id, &member).is_some() {
        return Err(Error::AlreadyPaid);
    }

    let group = storage::load_group(env, collection.group_id)?;
    let amount = collection.amount;
    let paid_at = env.ledger().timestamp();
    storage::save_payment(
        env,
        collection_id,
        &member,
        &Payment {
            paid_at,
            refunded: false,
        },
    );
    collection.total += amount;
    collection.balance += amount;
    storage::save_collection(env, collection_id, &collection);

    TokenClient::new(env, &group.token).transfer(&member, env.current_contract_address(), &amount);
    Paid {
        collection_id,
        member,
        amount,
        paid_at,
    }
    .publish(env);
    Ok(())
}

/// Needs no signature: the money can only go back to the member who paid it.
pub fn refund(env: &Env, collection_id: u32, member: Address) -> Result<(), Error> {
    let mut collection = storage::load_collection(env, collection_id)?;
    if storage::status(env, &collection) != CollectionStatus::Failed {
        return Err(Error::NotRefundable);
    }
    let mut payment = storage::load_payment(env, collection_id, &member).ok_or(Error::NotPaid)?;
    if payment.refunded {
        return Err(Error::AlreadyRefunded);
    }

    let group = storage::load_group(env, collection.group_id)?;
    let amount = collection.amount;
    payment.refunded = true;
    storage::save_payment(env, collection_id, &member, &payment);
    collection.balance -= amount;
    storage::save_collection(env, collection_id, &collection);

    TokenClient::new(env, &group.token).transfer(&env.current_contract_address(), &member, &amount);
    Refunded {
        collection_id,
        member,
        amount,
    }
    .publish(env);
    Ok(())
}

pub fn get_collection(env: &Env, collection_id: u32) -> Result<CollectionView, Error> {
    let collection = storage::load_collection(env, collection_id)?;
    let status = storage::status(env, &collection);
    Ok(CollectionView { collection, status })
}

pub fn get_payments(
    env: &Env,
    collection_id: u32,
    start: u32,
    limit: u32,
) -> Result<Vec<(Address, Option<u64>, bool)>, Error> {
    let collection = storage::load_collection(env, collection_id)?;
    let mut rows = Vec::new(env);
    for member in groups::get_members(env, collection.group_id, start, limit)? {
        let row = match storage::load_payment(env, collection_id, &member) {
            Some(payment) => (member, Some(payment.paid_at), payment.refunded),
            None => (member, None, false),
        };
        rows.push_back(row);
    }
    Ok(rows)
}
