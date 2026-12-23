use soroban_sdk::testutils::{Address as _, Events as _};
use soroban_sdk::{Address, Event as _, Vec};

use super::common::Setup;
use crate::errors::Error;
use crate::events::{GroupCreated, MemberAdded};
use crate::types::MAX_MEMBERS_PER_CALL;

fn addresses(s: &Setup, count: u32) -> Vec<Address> {
    let mut list = Vec::new(&s.env);
    for _ in 0..count {
        list.push_back(Address::generate(&s.env));
    }
    list
}

#[test]
fn create_group_saves_the_group_and_emits_an_event() {
    let s = Setup::new();
    let id = s.client.create_group(
        &s.officer(0),
        &s.text("Reunion"),
        &s.token.address,
        &s.officers,
    );
    assert_eq!(s.env.auths()[0].0, s.officer(0));
    assert_eq!(
        s.env.events().all(),
        [GroupCreated {
            group_id: id,
            creator: s.officer(0),
            token: s.token.address.clone(),
            officers: s.officers.clone(),
        }
        .to_xdr(&s.env, &s.client.address)]
    );

    let group = s.client.get_group(&id);
    assert_eq!(group.name, s.text("Reunion"));
    assert_eq!(group.token, s.token.address);
    assert_eq!(group.officers, s.officers);
    assert_eq!(group.member_count, 0);
    assert!(!s.client.is_member(&id, &s.officer(0)));

    let second = s.client.create_group(
        &s.officer(0),
        &s.text("Trip"),
        &s.token.address,
        &s.officers,
    );
    assert_ne!(id, second);
}

#[test]
fn create_group_accepts_three_to_five_officers() {
    let s = Setup::new();
    for (count, ok) in [(0, false), (2, false), (3, true), (5, true), (6, false)] {
        let officers = addresses(&s, count);
        let creator = officers.first().unwrap_or_else(|| s.officer(0));
        let result = s
            .client
            .try_create_group(&creator, &s.text("G"), &s.token.address, &officers);
        if ok {
            assert!(result.is_ok(), "{count} officers");
        } else {
            assert_eq!(result, Err(Ok(Error::BadOfficerList)), "{count} officers");
        }
    }
}

#[test]
fn create_group_rejects_duplicates_and_an_outside_creator() {
    let s = Setup::new();
    let name = s.text("G");
    let outsider = Address::generate(&s.env);
    assert_eq!(
        s.client
            .try_create_group(&outsider, &name, &s.token.address, &s.officers),
        Err(Ok(Error::BadOfficerList))
    );
    let duplicated = Vec::from_array(&s.env, [s.officer(0), s.officer(1), s.officer(0)]);
    assert_eq!(
        s.client
            .try_create_group(&s.officer(0), &name, &s.token.address, &duplicated),
        Err(Ok(Error::BadOfficerList))
    );
}

#[test]
fn create_group_limits_the_name_length() {
    let s = Setup::new();
    let create = |name: &str| {
        s.client
            .try_create_group(&s.officer(0), &s.text(name), &s.token.address, &s.officers)
    };
    assert!(create(&"a".repeat(64)).is_ok());
    assert_eq!(create(&"a".repeat(65)), Err(Ok(Error::TooLong)));
}

#[test]
fn create_group_needs_the_creators_signature() {
    let s = Setup::new();
    s.reject_all_signatures();
    let result =
        s.client
            .try_create_group(&s.officer(0), &s.text("G"), &s.token.address, &s.officers);
    assert!(matches!(result, Err(Err(_))));
}

#[test]
fn add_members_skips_people_already_added() {
    let s = Setup::new();
    let group = s.save_group(&Vec::new(&s.env));
    let people = addresses(&s, 2);
    let (a, b) = (people.get_unchecked(0), people.get_unchecked(1));

    s.client.add_members(
        &s.officer(1),
        &group,
        &Vec::from_array(&s.env, [a.clone(), a.clone()]),
    );
    assert_eq!(s.env.auths()[0].0, s.officer(1));
    assert_eq!(
        s.env.events().all(),
        [MemberAdded {
            group_id: group,
            member: a.clone(),
        }
        .to_xdr(&s.env, &s.client.address)]
    );

    s.client.add_members(&s.officer(1), &group, &people);
    assert_eq!(s.client.get_group(&group).member_count, 2);
    assert_eq!(s.client.get_members(&group, &0, &20), people);
    assert!(s.client.is_member(&group, &a) && s.client.is_member(&group, &b));
}

/// The SDK fails any test call that goes over mainnet's per-transaction limits.
#[test]
fn a_full_batch_of_members_fits_in_one_transaction() {
    let s = Setup::new();
    let group = s.save_group(&Vec::new(&s.env));
    s.client
        .add_members(&s.officer(0), &group, &addresses(&s, MAX_MEMBERS_PER_CALL));
    let used = s.env.cost_estimate().resources();
    std::println!("add_members with {MAX_MEMBERS_PER_CALL}: {used:?}");
    assert_eq!(
        s.client.get_group(&group).member_count,
        MAX_MEMBERS_PER_CALL
    );
}

#[test]
fn add_members_rejects_bad_calls() {
    let s = Setup::new();
    let group = s.save_group(&Vec::new(&s.env));
    let one = addresses(&s, 1);
    assert_eq!(
        s.client.try_add_members(&s.officer(0), &99, &one),
        Err(Ok(Error::GroupNotFound))
    );
    assert_eq!(
        s.client
            .try_add_members(&Address::generate(&s.env), &group, &one),
        Err(Ok(Error::NotOfficer))
    );
    assert_eq!(
        s.client.try_add_members(
            &s.officer(0),
            &group,
            &addresses(&s, MAX_MEMBERS_PER_CALL + 1)
        ),
        Err(Ok(Error::TooMany))
    );
    s.reject_all_signatures();
    assert!(matches!(
        s.client.try_add_members(&s.officer(0), &group, &one),
        Err(Err(_))
    ));
    assert_eq!(s.client.get_group(&group).member_count, 0);
}

#[test]
fn get_members_pages_through_everyone() {
    let s = Setup::new();
    let people = addresses(&s, 25);
    let group = s.save_group(&people);
    assert_eq!(s.client.get_members(&group, &0, &20), people.slice(0..20));
    assert_eq!(s.client.get_members(&group, &20, &20), people.slice(20..25));
    assert!(s.client.get_members(&group, &25, &20).is_empty());
    assert!(s.client.get_members(&group, &u32::MAX, &20).is_empty());
    assert_eq!(
        s.client.try_get_members(&group, &0, &21),
        Err(Ok(Error::TooMany))
    );
}

#[test]
fn reading_a_missing_group_fails() {
    let s = Setup::new();
    assert_eq!(s.client.try_get_group(&99), Err(Ok(Error::GroupNotFound)));
    assert_eq!(
        s.client.try_get_members(&99, &0, &20),
        Err(Ok(Error::GroupNotFound))
    );
    assert!(!s.client.is_member(&99, &s.officer(0)));
}
