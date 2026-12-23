//! Tests for the shared helpers in `storage.rs`.

use soroban_sdk::testutils::storage::Persistent as _;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::Address;

use super::common::{Setup, START};
use crate::errors::Error;
use crate::storage;
use crate::types::{CollectionStatus, DataKey, DAY_IN_SECONDS, TTL_EXTEND_TO};

fn status_of(s: &Setup, collection_id: u32) -> CollectionStatus {
    s.in_contract(|| {
        let collection = storage::load_collection(&s.env, collection_id).unwrap();
        storage::status(&s.env, &collection)
    })
}

#[test]
fn status_below_target_changes_only_after_the_deadline() {
    let s = Setup::new();
    let (group, _) = s.save_group(3);
    let collection = s.save_collection(group, 100, 99);
    let deadline = START + 7 * DAY_IN_SECONDS;

    assert_eq!(status_of(&s, collection), CollectionStatus::Open);
    s.set_time(deadline);
    assert_eq!(status_of(&s, collection), CollectionStatus::Open);
    s.set_time(deadline + 1);
    assert_eq!(status_of(&s, collection), CollectionStatus::Failed);
}

#[test]
fn status_at_exactly_the_target_is_funded_for_good() {
    let s = Setup::new();
    let (group, _) = s.save_group(3);
    let collection = s.save_collection(group, 100, 100);

    assert_eq!(status_of(&s, collection), CollectionStatus::Funded);
    s.set_time(START + 365 * DAY_IN_SECONDS);
    assert_eq!(status_of(&s, collection), CollectionStatus::Funded);
}

#[test]
fn ids_count_up_separately() {
    let s = Setup::new();
    s.in_contract(|| {
        assert_eq!(storage::take_group_id(&s.env), 0);
        assert_eq!(storage::take_group_id(&s.env), 1);
        assert_eq!(storage::take_collection_id(&s.env), 0);
        assert_eq!(storage::take_payout_id(&s.env), 0);
    });
}

#[test]
fn members_are_found_by_address_and_position() {
    let s = Setup::new();
    let (group, _) = s.save_group(3);
    let member = s.save_member(group, 50);

    assert_eq!(s.balance(&member), 50);
    s.in_contract(|| {
        assert!(storage::is_member(&s.env, group, &member));
        assert!(!storage::is_member(&s.env, group + 1, &member));
        assert_eq!(storage::member_at(&s.env, group, 0), Some(member.clone()));
        assert_eq!(storage::member_at(&s.env, group, 1), None);
    });
}

#[test]
fn missing_entries_return_their_error() {
    let s = Setup::new();
    let nobody = Address::generate(&s.env);
    s.in_contract(|| {
        assert_eq!(storage::load_group(&s.env, 9), Err(Error::GroupNotFound));
        assert_eq!(
            storage::load_collection(&s.env, 9),
            Err(Error::CollectionNotFound)
        );
        assert_eq!(storage::load_payout(&s.env, 9), Err(Error::PayoutNotFound));
        assert_eq!(
            storage::load_officer_change(&s.env, 9, &nobody),
            Err(Error::ProposalNotFound)
        );
    });
}

#[test]
fn require_officer_rejects_everyone_else() {
    let s = Setup::new();
    let (id, officers) = s.save_group(3);
    let outsider = Address::generate(&s.env);
    s.in_contract(|| {
        let group = storage::load_group(&s.env, id).unwrap();
        assert_eq!(
            storage::require_officer(&group, &officers.get_unchecked(0)),
            Ok(())
        );
        assert_eq!(
            storage::require_officer(&group, &outsider),
            Err(Error::NotOfficer)
        );
    });
}

#[test]
#[should_panic(expected = "Unauthorized")]
fn require_officer_needs_the_signature() {
    let s = Setup::new();
    let (id, officers) = s.save_group(3);
    s.env.set_auths(&[]);
    s.in_contract(|| {
        let group = storage::load_group(&s.env, id).unwrap();
        let _ = storage::require_officer(&group, &officers.get_unchecked(0));
    });
}

#[test]
fn saving_extends_the_lifetime() {
    let s = Setup::new();
    let (group, _) = s.save_group(3);
    let ttl = s.in_contract(|| s.env.storage().persistent().get_ttl(&DataKey::Group(group)));
    assert_eq!(ttl, TTL_EXTEND_TO);
}
