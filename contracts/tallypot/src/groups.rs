use soroban_sdk::{Address, Env, String, Vec};

use crate::errors::Error;
use crate::events::{GroupCreated, MemberAdded};
use crate::storage;
use crate::types::{
    DataKey, Group, MAX_MEMBERS_PER_CALL, MAX_OFFICERS, MAX_PAGE, MAX_TEXT, MIN_OFFICERS,
};

pub fn create_group(
    env: &Env,
    creator: Address,
    name: String,
    token: Address,
    officers: Vec<Address>,
) -> Result<u32, Error> {
    creator.require_auth();
    if name.len() > MAX_TEXT {
        return Err(Error::TooLong);
    }
    if !(MIN_OFFICERS..=MAX_OFFICERS).contains(&officers.len()) {
        return Err(Error::BadOfficerList);
    }
    if has_duplicates(&officers) || !officers.contains(&creator) {
        return Err(Error::BadOfficerList);
    }

    let group_id = storage::next_id(env, &DataKey::NextGroupId);
    storage::save_group(
        env,
        group_id,
        &Group {
            name,
            token: token.clone(),
            officers: officers.clone(),
            member_count: 0,
        },
    );
    GroupCreated {
        group_id,
        creator,
        token,
        officers,
    }
    .publish(env);
    Ok(group_id)
}

pub fn add_members(
    env: &Env,
    officer: Address,
    group_id: u32,
    addresses: Vec<Address>,
) -> Result<(), Error> {
    let mut group = storage::load_group(env, group_id)?;
    storage::require_officer(&group, &officer)?;
    if addresses.len() > MAX_MEMBERS_PER_CALL {
        return Err(Error::TooMany);
    }

    for member in addresses {
        if storage::is_member(env, group_id, &member) {
            continue;
        }
        storage::save_member(env, group_id, group.member_count, &member);
        group.member_count += 1;
        MemberAdded { group_id, member }.publish(env);
    }
    storage::save_group(env, group_id, &group);
    Ok(())
}

pub fn get_members(
    env: &Env,
    group_id: u32,
    start: u32,
    limit: u32,
) -> Result<Vec<Address>, Error> {
    let group = storage::load_group(env, group_id)?;
    if limit > MAX_PAGE {
        return Err(Error::TooMany);
    }

    let end = start.saturating_add(limit).min(group.member_count);
    let mut members = Vec::new(env);
    for index in start..end {
        if let Some(member) = storage::load_member_at(env, group_id, index) {
            members.push_back(member);
        }
    }
    Ok(members)
}

fn has_duplicates(addresses: &Vec<Address>) -> bool {
    addresses
        .iter()
        .enumerate()
        .any(|(i, a)| addresses.iter().skip(i + 1).any(|b| a == b))
}
