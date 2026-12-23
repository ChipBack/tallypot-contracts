//! Tests for `officers.rs`.

use soroban_sdk::testutils::{Address as _, Events as _};
use soroban_sdk::{vec, Address, Event as _};

use super::common::{Setup, NOTICE, START};
use crate::errors::Error;
use crate::events::{OfficerChangeProposed, OfficerChanged};
use crate::types::{OfficerChange, REQUEST_TTL};

/// A group whose officers are `a`, `b` and `c`. `new` is not an officer.
struct Trio {
    s: Setup,
    group: u32,
    a: Address,
    b: Address,
    c: Address,
    new: Address,
}

impl Trio {
    fn new() -> Self {
        let s = Setup::new();
        let (group, officers) = s.save_group(3);
        let new = Address::generate(&s.env);
        Self {
            s,
            group,
            a: officers.get_unchecked(0),
            b: officers.get_unchecked(1),
            c: officers.get_unchecked(2),
            new,
        }
    }

    fn propose(&self, officer: &Address, old: &Address, new: &Address) -> Result<(), Error> {
        self.s
            .client
            .try_propose_officer_change(officer, &self.group, old, new)
            .map(|_| ())
            .map_err(|e| e.unwrap())
    }

    fn approve(
        &self,
        officer: &Address,
        proposer: &Address,
        old: &Address,
        new: &Address,
    ) -> Result<(), Error> {
        self.s
            .client
            .try_approve_officer_change(officer, &self.group, proposer, old, new)
            .map(|_| ())
            .map_err(|e| e.unwrap())
    }

    fn officers(&self) -> soroban_sdk::Vec<Address> {
        self.s.client.get_group(&self.group).officers
    }
}

#[test]
fn a_proposal_is_saved_and_changes_nothing_yet() {
    let t = Trio::new();
    t.s.client
        .propose_officer_change(&t.a, &t.group, &t.c, &t.new);
    assert_eq!(t.s.env.auths().len(), 1);
    assert_eq!(t.s.env.auths()[0].0, t.a);
    assert_eq!(
        t.s.env.events().all(),
        [OfficerChangeProposed {
            group_id: t.group,
            proposer: t.a.clone(),
            old: t.c.clone(),
            new: t.new.clone(),
        }
        .to_xdr(&t.s.env, &t.s.client.address)]
    );

    assert_eq!(
        t.s.client.get_officer_change(&t.group, &t.a),
        OfficerChange {
            old: t.c.clone(),
            new: t.new.clone(),
            expires_at: START + REQUEST_TTL,
        }
    );
    assert_eq!(
        t.officers(),
        vec![&t.s.env, t.a.clone(), t.b.clone(), t.c.clone()]
    );
}

#[test]
fn two_officers_replace_a_third() {
    let t = Trio::new();
    t.s.client
        .propose_officer_change(&t.a, &t.group, &t.c, &t.new);
    t.s.client
        .approve_officer_change(&t.b, &t.group, &t.a, &t.c, &t.new);
    assert_eq!(t.s.env.auths().len(), 1);
    assert_eq!(t.s.env.auths()[0].0, t.b);
    assert_eq!(
        t.s.env.events().all(),
        [OfficerChanged {
            group_id: t.group,
            old: t.c.clone(),
            new: t.new.clone(),
        }
        .to_xdr(&t.s.env, &t.s.client.address)]
    );

    assert_eq!(
        t.officers(),
        vec![&t.s.env, t.a.clone(), t.b.clone(), t.new.clone()]
    );
    assert_eq!(
        t.s.client.try_get_officer_change(&t.group, &t.a),
        Err(Ok(Error::ProposalNotFound))
    );
}

#[test]
fn one_officer_alone_cannot_replace_anyone() {
    let t = Trio::new();
    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    assert_eq!(
        t.approve(&t.a, &t.a, &t.c, &t.new),
        Err(Error::ApproverNotAllowed)
    );
    assert_eq!(
        t.approve(&t.c, &t.a, &t.c, &t.new),
        Err(Error::ApproverNotAllowed)
    );
    assert_eq!(
        t.approve(&t.new, &t.a, &t.c, &t.new),
        Err(Error::NotOfficer)
    );
    assert!(t.officers().contains(&t.c));
}

#[test]
fn the_replaced_officer_loses_every_right() {
    let t = Trio::new();
    let collection = t.s.save_collection(t.group, 100, 100);
    let payee = t.s.user(0);
    let note = t.s.text("Hall");
    let pending =
        t.s.client
            .request_payout(&t.a, &collection, &payee, &10, &note);
    // Left behind by the officer who is about to be replaced.
    let stranger = Address::generate(&t.s.env);
    assert_eq!(t.propose(&t.c, &t.b, &stranger), Ok(()));

    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    assert_eq!(t.approve(&t.b, &t.a, &t.c, &t.new), Ok(()));

    let member = soroban_sdk::vec![&t.s.env, stranger.clone()];
    let refused = Err(Ok(Error::NotOfficer));
    let client = &t.s.client;
    assert_eq!(client.try_add_members(&t.c, &t.group, &member), refused);
    assert_eq!(client.try_approve_payout(&t.c, &pending), refused);
    assert_eq!(
        client.try_request_payout(&t.c, &collection, &payee, &10, &note),
        Err(Ok(Error::NotOfficer))
    );
    assert_eq!(
        client.try_open_collection(&t.c, &t.group, &note, &10, &10, &(START + 1), &NOTICE),
        Err(Ok(Error::NotOfficer))
    );
    assert_eq!(t.propose(&t.c, &t.a, &stranger), Err(Error::NotOfficer));
    assert_eq!(
        t.approve(&t.a, &t.c, &t.b, &stranger),
        Err(Error::NotOfficer)
    );

    // The new officer has them instead.
    client.approve_payout(&t.new, &pending);
    t.s.set_time(START + NOTICE);
    client.execute_payout(&pending);
    assert_eq!(t.s.balance(&payee), 10);
}

#[test]
fn a_proposal_is_checked() {
    let t = Trio::new();
    let outsider = Address::generate(&t.s.env);
    assert_eq!(t.propose(&outsider, &t.c, &t.new), Err(Error::NotOfficer));
    assert_eq!(
        t.propose(&t.a, &outsider, &t.new),
        Err(Error::BadOfficerList)
    );
    assert_eq!(t.propose(&t.a, &t.c, &t.b), Err(Error::BadOfficerList));
    assert_eq!(t.propose(&t.a, &t.c, &t.c), Err(Error::BadOfficerList));
    assert_eq!(
        t.propose(&t.a, &t.a, &t.new),
        Err(Error::ApproverNotAllowed)
    );
    assert_eq!(
        t.s.client
            .try_propose_officer_change(&t.a, &99, &t.c, &t.new),
        Err(Ok(Error::GroupNotFound))
    );
}

#[test]
fn an_approval_must_match_the_current_proposal() {
    let t = Trio::new();
    let other = Address::generate(&t.s.env);
    assert_eq!(
        t.approve(&t.b, &t.a, &t.c, &t.new),
        Err(Error::ProposalNotFound)
    );

    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    // `a` swaps in someone else before `b` approves what they saw.
    assert_eq!(t.propose(&t.a, &t.c, &other), Ok(()));
    assert_eq!(
        t.approve(&t.b, &t.a, &t.c, &t.new),
        Err(Error::ProposalNotFound)
    );
    assert_eq!(
        t.approve(&t.b, &t.a, &t.a, &other),
        Err(Error::ProposalNotFound)
    );
    assert_eq!(t.approve(&t.b, &t.a, &t.c, &other), Ok(()));
}

#[test]
fn one_officer_cannot_overwrite_anothers_proposal() {
    let t = Trio::new();
    let other = Address::generate(&t.s.env);
    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    assert_eq!(t.propose(&t.c, &t.a, &other), Ok(()));
    assert_eq!(t.approve(&t.b, &t.a, &t.c, &t.new), Ok(()));
}

#[test]
fn a_proposal_overtaken_by_another_change_fails() {
    let t = Trio::new();
    let other = Address::generate(&t.s.env);
    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    assert_eq!(t.propose(&t.b, &t.c, &other), Ok(()));
    assert_eq!(t.approve(&t.b, &t.a, &t.c, &t.new), Ok(()));
    // `c` is already gone.
    assert_eq!(
        t.approve(&t.a, &t.b, &t.c, &other),
        Err(Error::BadOfficerList)
    );

    // `new` is already in.
    let s = Trio::new();
    assert_eq!(s.propose(&s.a, &s.c, &s.new), Ok(()));
    assert_eq!(s.propose(&s.c, &s.b, &s.new), Ok(()));
    assert_eq!(s.approve(&s.a, &s.c, &s.b, &s.new), Ok(()));
    assert_eq!(
        s.approve(&s.new, &s.a, &s.c, &s.new),
        Err(Error::BadOfficerList)
    );
}

#[test]
fn a_proposal_can_be_approved_up_to_its_last_second() {
    let t = Trio::new();
    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    t.s.set_time(START + REQUEST_TTL + 1);
    assert_eq!(
        t.approve(&t.b, &t.a, &t.c, &t.new),
        Err(Error::RequestExpired)
    );
    t.s.set_time(START + REQUEST_TTL);
    assert_eq!(t.approve(&t.b, &t.a, &t.c, &t.new), Ok(()));
}

#[test]
fn every_write_needs_a_signature() {
    let t = Trio::new();
    assert_eq!(t.propose(&t.a, &t.c, &t.new), Ok(()));
    t.s.env.set_auths(&[]);
    let client = &t.s.client;
    assert!(matches!(
        client.try_propose_officer_change(&t.b, &t.group, &t.c, &t.new),
        Err(Err(_))
    ));
    assert!(matches!(
        client.try_approve_officer_change(&t.b, &t.group, &t.a, &t.c, &t.new),
        Err(Err(_))
    ));
    assert!(t.officers().contains(&t.c));
}
