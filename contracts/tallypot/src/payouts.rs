use soroban_sdk::{token::TokenClient, Address, Env, String};

use crate::errors::Error;
use crate::events::{
    PayoutApproved, PayoutCancelled, PayoutExecuted, PayoutFailed, PayoutRequested,
};
use crate::storage;
use crate::types::{CollectionStatus, Payout, PayoutStatus, MAX_TEXT, REQUEST_TTL};

/// Does not reserve the money: the balance is checked again at approval and payment.
pub fn request_payout(
    env: &Env,
    officer: Address,
    collection_id: u32,
    payee: Address,
    amount: i128,
    note: String,
) -> Result<u32, Error> {
    let collection = storage::load_collection(env, collection_id)?;
    let group = storage::load_group(env, collection.group_id)?;
    storage::require_officer(&group, &officer)?;
    storage::require_funded(env, &collection)?;
    if amount <= 0 {
        return Err(Error::BadAmount);
    }
    if amount > collection.balance {
        return Err(Error::InsufficientBalance);
    }
    if payee == env.current_contract_address() {
        return Err(Error::BadPayee);
    }
    if note.len() > MAX_TEXT {
        return Err(Error::TooLong);
    }

    let payout_id = storage::take_payout_id(env);
    let expires_at = env.ledger().timestamp() + REQUEST_TTL;
    storage::save_payout(
        env,
        payout_id,
        &Payout {
            collection_id,
            payee: payee.clone(),
            amount,
            note: note.clone(),
            requested_by: officer.clone(),
            approved_by: None,
            payable_at: None,
            expires_at,
            status: PayoutStatus::Pending,
        },
    );
    storage::extend_instance(env);
    PayoutRequested {
        collection_id,
        payout_id,
        requested_by: officer,
        payee,
        amount,
        note,
        expires_at,
    }
    .publish(env);
    Ok(payout_id)
}

/// Starts the wait. Nothing is paid until `execute_payout`.
pub fn approve_payout(env: &Env, officer: Address, payout_id: u32) -> Result<(), Error> {
    let mut payout = storage::load_payout(env, payout_id)?;
    let mut collection = storage::load_collection(env, payout.collection_id)?;
    let group = storage::load_group(env, collection.group_id)?;
    storage::require_officer(&group, &officer)?;
    storage::require_funded(env, &collection)?;
    if payout.status != PayoutStatus::Pending {
        return Err(Error::PayoutNotPending);
    }
    if env.ledger().timestamp() > payout.expires_at {
        return Err(Error::RequestExpired);
    }
    if officer == payout.requested_by || officer == payout.payee {
        return Err(Error::ApproverNotAllowed);
    }
    // The requester may have been replaced since asking.
    if !group.officers.contains(&payout.requested_by) {
        return Err(Error::NotOfficer);
    }
    if payout.amount > collection.balance {
        return Err(Error::InsufficientBalance);
    }
    if storage::has_live_payout(env, &collection)? {
        return Err(Error::PayoutAlreadyLive);
    }

    let payable_at = env.ledger().timestamp() + collection.notice;
    let expires_at = payable_at + REQUEST_TTL;
    payout.status = PayoutStatus::Approved;
    payout.approved_by = Some(officer.clone());
    payout.payable_at = Some(payable_at);
    payout.expires_at = expires_at;
    storage::save_payout(env, payout_id, &payout);
    collection.approved_payout = Some(payout_id);
    storage::save_collection(env, payout.collection_id, &collection);

    storage::extend_instance(env);
    PayoutApproved {
        collection_id: payout.collection_id,
        payout_id,
        approved_by: officer,
        payable_at,
        expires_at,
    }
    .publish(env);
    Ok(())
}

/// Needs no signature: two officers signed, and the money can only go to the payee.
///
/// A payout that can no longer be paid is recorded as failed and returned as such,
/// because an error would undo the record.
pub fn execute_payout(env: &Env, payout_id: u32) -> Result<PayoutStatus, Error> {
    let mut payout = storage::load_payout(env, payout_id)?;
    let (PayoutStatus::Approved, Some(approved_by), Some(payable_at)) =
        (payout.status, payout.approved_by.clone(), payout.payable_at)
    else {
        return Err(Error::PayoutNotApproved);
    };
    let now = env.ledger().timestamp();
    if now < payable_at {
        return Err(Error::PayoutNotReady);
    }
    if now > payout.expires_at {
        return Err(Error::RequestExpired);
    }

    let mut collection = storage::load_collection(env, payout.collection_id)?;
    let group = storage::load_group(env, collection.group_id)?;
    // A closed collection may still hold enough, but that money is for its payers.
    let can_pay = storage::status(env, &collection) == CollectionStatus::Funded
        && payout.amount <= collection.balance
        && group.officers.contains(&payout.requested_by)
        && group.officers.contains(&approved_by);
    payout.status = if can_pay {
        PayoutStatus::Executed
    } else {
        PayoutStatus::Failed
    };
    storage::save_payout(env, payout_id, &payout);
    collection.approved_payout = None;
    if can_pay {
        collection.balance -= payout.amount;
    }
    storage::save_collection(env, payout.collection_id, &collection);
    storage::extend_instance(env);

    if !can_pay {
        PayoutFailed {
            collection_id: payout.collection_id,
            payout_id,
        }
        .publish(env);
        return Ok(payout.status);
    }
    TokenClient::new(env, &group.token).transfer(
        &env.current_contract_address(),
        &payout.payee,
        &payout.amount,
    );
    PayoutExecuted {
        collection_id: payout.collection_id,
        payout_id,
        approved_by,
        payee: payout.payee,
        amount: payout.amount,
    }
    .publish(env);
    Ok(payout.status)
}

/// Only the requester can cancel. Otherwise one officer could block every payout.
pub fn cancel_payout(env: &Env, payout_id: u32) -> Result<(), Error> {
    let mut payout = storage::load_payout(env, payout_id)?;
    payout.requested_by.require_auth();
    if !matches!(
        payout.status,
        PayoutStatus::Pending | PayoutStatus::Approved
    ) {
        return Err(Error::PayoutNotPending);
    }

    payout.status = PayoutStatus::Cancelled;
    storage::save_payout(env, payout_id, &payout);
    // If this one expired, another payout may be the live one: leave that alone.
    let mut collection = storage::load_collection(env, payout.collection_id)?;
    if collection.approved_payout == Some(payout_id) {
        collection.approved_payout = None;
        storage::save_collection(env, payout.collection_id, &collection);
    }
    storage::extend_instance(env);
    PayoutCancelled {
        collection_id: payout.collection_id,
        payout_id,
    }
    .publish(env);
    Ok(())
}

pub fn get_payout(env: &Env, payout_id: u32) -> Result<Payout, Error> {
    storage::load_payout(env, payout_id)
}
