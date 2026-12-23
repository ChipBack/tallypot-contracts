use soroban_sdk::{Address, Env};

use crate::errors::Error;
use crate::events::{OfficerChangeProposed, OfficerChanged};
use crate::storage;
use crate::types::{OfficerChange, REQUEST_TTL};

/// Each officer has one slot, so a new proposal replaces only their own.
pub fn propose_officer_change(
    env: &Env,
    officer: Address,
    group_id: u32,
    old: Address,
    new: Address,
) -> Result<(), Error> {
    let group = storage::load_group(env, group_id)?;
    storage::require_officer(&group, &officer)?;
    if !group.officers.contains(&old) || group.officers.contains(&new) {
        return Err(Error::BadOfficerList);
    }
    if officer == old {
        return Err(Error::ApproverNotAllowed);
    }

    storage::save_officer_change(
        env,
        group_id,
        &officer,
        &OfficerChange {
            old: old.clone(),
            new: new.clone(),
            expires_at: env.ledger().timestamp() + REQUEST_TTL,
        },
    );
    storage::extend_instance(env);
    OfficerChangeProposed {
        group_id,
        proposer: officer,
        old,
        new,
    }
    .publish(env);
    Ok(())
}

pub fn approve_officer_change(
    env: &Env,
    officer: Address,
    group_id: u32,
    proposer: Address,
    old: Address,
    new: Address,
) -> Result<(), Error> {
    let mut group = storage::load_group(env, group_id)?;
    storage::require_officer(&group, &officer)?;
    let change = storage::load_officer_change(env, group_id, &proposer)?;
    // The proposer may have changed it since the approver looked.
    if change.old != old || change.new != new {
        return Err(Error::ProposalNotFound);
    }
    if env.ledger().timestamp() > change.expires_at {
        return Err(Error::RequestExpired);
    }
    if officer == proposer || officer == old {
        return Err(Error::ApproverNotAllowed);
    }
    if !group.officers.contains(&proposer) {
        return Err(Error::NotOfficer);
    }
    if group.officers.contains(&new) {
        return Err(Error::BadOfficerList);
    }
    let position = group
        .officers
        .first_index_of(&old)
        .ok_or(Error::BadOfficerList)?;

    group.officers.set(position, new.clone());
    storage::save_group(env, group_id, &group);
    storage::remove_officer_change(env, group_id, &proposer);
    storage::extend_instance(env);
    OfficerChanged { group_id, old, new }.publish(env);
    Ok(())
}

pub fn get_officer_change(
    env: &Env,
    group_id: u32,
    proposer: Address,
) -> Result<OfficerChange, Error> {
    storage::load_officer_change(env, group_id, &proposer)
}
