use soroban_sdk::{token::TokenClient, Address, Env, String};

use crate::errors::Error;
use crate::events::{PayoutCancelled, PayoutExecuted, PayoutRequested};
use crate::storage;
use crate::types::{CollectionStatus, Payout, PayoutStatus, MAX_TEXT, REQUEST_TTL};

/// Does not reserve the money: the balance is checked again at approval.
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
    if storage::status(env, &collection) != CollectionStatus::Funded {
        return Err(Error::NotFunded);
    }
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

pub fn approve_payout(env: &Env, officer: Address, payout_id: u32) -> Result<(), Error> {
    let mut payout = storage::load_payout(env, payout_id)?;
    let mut collection = storage::load_collection(env, payout.collection_id)?;
    let group = storage::load_group(env, collection.group_id)?;
    storage::require_officer(&group, &officer)?;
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

    payout.status = PayoutStatus::Executed;
    storage::save_payout(env, payout_id, &payout);
    collection.balance -= payout.amount;
    storage::save_collection(env, payout.collection_id, &collection);

    storage::extend_instance(env);
    TokenClient::new(env, &group.token).transfer(
        &env.current_contract_address(),
        &payout.payee,
        &payout.amount,
    );
    PayoutExecuted {
        collection_id: payout.collection_id,
        payout_id,
        approved_by: officer,
        payee: payout.payee,
        amount: payout.amount,
    }
    .publish(env);
    Ok(())
}

/// Only the requester can cancel. Otherwise one officer could block every payout.
pub fn cancel_payout(env: &Env, payout_id: u32) -> Result<(), Error> {
    let mut payout = storage::load_payout(env, payout_id)?;
    payout.requested_by.require_auth();
    if payout.status != PayoutStatus::Pending {
        return Err(Error::PayoutNotPending);
    }

    payout.status = PayoutStatus::Cancelled;
    storage::save_payout(env, payout_id, &payout);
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
