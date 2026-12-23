use soroban_sdk::{token::TokenClient, Address, Env, String, Vec};

use crate::errors::Error;
use crate::events::{ChippedBack, CollectionOpened, Paid, Refunded};
use crate::groups;
use crate::storage;
use crate::types::{
    Collection, CollectionInfo, CollectionStatus, MemberPayment, Payment, MAX_DURATION, MAX_NOTICE,
    MAX_TEXT,
};

#[allow(clippy::too_many_arguments)]
pub fn open_collection(
    env: &Env,
    officer: Address,
    group_id: u32,
    title: String,
    amount: i128,
    target: i128,
    deadline: u64,
    notice: u64,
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
    if !(storage::min_notice(env)..=MAX_NOTICE).contains(&notice) {
        return Err(Error::BadNotice);
    }

    let collection_id = storage::take_collection_id(env);
    storage::save_collection(
        env,
        collection_id,
        &Collection {
            group_id,
            title: title.clone(),
            amount,
            target,
            deadline,
            notice,
            total: 0,
            balance: 0,
            left: 0,
            approved_payout: None,
        },
    );
    storage::extend_instance(env);
    CollectionOpened {
        group_id,
        collection_id,
        title,
        amount,
        target,
        deadline,
        notice,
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
    if storage::get_payment(env, collection_id, &member).is_some() {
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
            chipped_back: None,
        },
    );
    collection.total += amount;
    collection.balance += amount;
    storage::save_collection(env, collection_id, &collection);

    storage::extend_instance(env);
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
    let mut payment = storage::get_payment(env, collection_id, &member).ok_or(Error::NotPaid)?;
    if payment.refunded {
        return Err(Error::AlreadyRefunded);
    }

    let group = storage::load_group(env, collection.group_id)?;
    let amount = collection.amount;
    payment.refunded = true;
    storage::save_payment(env, collection_id, &member, &payment);
    collection.balance -= amount;
    storage::save_collection(env, collection_id, &collection);

    storage::extend_instance(env);
    TokenClient::new(env, &group.token).transfer(&env.current_contract_address(), &member, &amount);
    Refunded {
        collection_id,
        member,
        amount,
    }
    .publish(env);
    Ok(())
}

/// Pays the member an equal share of what is left. Works only while an approved
/// payout has not been paid, so members can leave before the money does.
///
/// Every payer paid the same amount and the balance is never above that amount per
/// payer still in, so a share is never more than the member paid.
pub fn chip_back(env: &Env, member: Address, collection_id: u32) -> Result<i128, Error> {
    member.require_auth();
    let mut collection = storage::load_collection(env, collection_id)?;
    if !storage::has_live_payout(env, &collection)? {
        return Err(Error::NoLivePayout);
    }
    let mut payment = storage::get_payment(env, collection_id, &member).ok_or(Error::NotPaid)?;
    if payment.chipped_back.is_some() {
        return Err(Error::AlreadyLeft);
    }

    let group = storage::load_group(env, collection.group_id)?;
    let still_in = collection.total / collection.amount - i128::from(collection.left);
    // Rounds down. What that leaves goes to whoever leaves last.
    let amount = collection.balance / still_in;
    payment.chipped_back = Some(amount);
    storage::save_payment(env, collection_id, &member, &payment);
    collection.balance -= amount;
    collection.left += 1;
    storage::save_collection(env, collection_id, &collection);

    storage::extend_instance(env);
    TokenClient::new(env, &group.token).transfer(&env.current_contract_address(), &member, &amount);
    ChippedBack {
        collection_id,
        member,
        amount,
    }
    .publish(env);
    Ok(amount)
}

pub fn get_collection(env: &Env, collection_id: u32) -> Result<CollectionInfo, Error> {
    let collection = storage::load_collection(env, collection_id)?;
    let status = storage::status(env, &collection);
    Ok(CollectionInfo { collection, status })
}

pub fn get_payments(
    env: &Env,
    collection_id: u32,
    start: u32,
    limit: u32,
) -> Result<Vec<MemberPayment>, Error> {
    let collection = storage::load_collection(env, collection_id)?;
    let mut rows = Vec::new(env);
    for member in groups::get_members(env, collection.group_id, start, limit)? {
        let payment = storage::get_payment(env, collection_id, &member);
        rows.push_back(MemberPayment {
            member,
            paid_at: payment.as_ref().map(|p| p.paid_at),
            refunded: payment.as_ref().is_some_and(|p| p.refunded),
            chipped_back: payment.and_then(|p| p.chipped_back),
        });
    }
    Ok(rows)
}
