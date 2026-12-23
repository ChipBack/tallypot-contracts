//! Tests for `payouts.rs`.

use soroban_sdk::testutils::{Address as _, Events as _};
use soroban_sdk::{Address, Event as _};

use super::common::{Setup, NOTICE, START};
use crate::errors::Error;
use crate::events::{
    PayoutApproved, PayoutCancelled, PayoutExecuted, PayoutFailed, PayoutRequested,
};
use crate::types::{PayoutStatus, DAY_IN_SECONDS, REQUEST_TTL};

const TEXT_65: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// A group of three officers and a collection holding 100, which was its target.
struct Funded {
    s: Setup,
    collection: u32,
    a: Address,
    b: Address,
    c: Address,
    payee: Address,
}

impl Funded {
    fn new() -> Self {
        let s = Setup::new();
        let (group, officers) = s.save_group(3);
        let collection = s.save_collection(group, 100, 100);
        let payee = s.user(0);
        Self {
            s,
            collection,
            a: officers.get_unchecked(0),
            b: officers.get_unchecked(1),
            c: officers.get_unchecked(2),
            payee,
        }
    }

    fn request(&self, amount: i128) -> u32 {
        self.s.client.request_payout(
            &self.a,
            &self.collection,
            &self.payee,
            &amount,
            &self.s.text("Hall"),
        )
    }

    fn try_request(
        &self,
        officer: &Address,
        collection: u32,
        payee: &Address,
        amount: i128,
        note: &str,
    ) -> Result<(), Error> {
        self.s
            .client
            .try_request_payout(officer, &collection, payee, &amount, &self.s.text(note))
            .map(|_| ())
            .map_err(|e| e.unwrap())
    }

    fn try_approve(&self, officer: &Address, payout: u32) -> Result<(), Error> {
        self.s
            .client
            .try_approve_payout(officer, &payout)
            .map(|_| ())
            .map_err(|e| e.unwrap())
    }

    fn try_execute(&self, payout: u32) -> Result<PayoutStatus, Error> {
        self.s
            .client
            .try_execute_payout(&payout)
            .map(|status| status.unwrap())
            .map_err(|e| e.unwrap())
    }

    /// Two officers replace `old` with a new address.
    fn replace(&self, old: &Address, proposer: &Address, approver: &Address) {
        let client = &self.s.client;
        let group = client.get_collection(&self.collection).collection.group_id;
        let new = Address::generate(&self.s.env);
        client.propose_officer_change(proposer, &group, old, &new);
        client.approve_officer_change(approver, &group, proposer, old, &new);
    }

    /// The payout the collection's slot points at.
    fn live(&self) -> Option<u32> {
        self.s
            .client
            .get_collection(&self.collection)
            .collection
            .approved_payout
    }

    fn held(&self) -> i128 {
        self.s
            .client
            .get_collection(&self.collection)
            .collection
            .balance
    }
}

#[test]
fn a_request_is_saved_without_moving_money() {
    let f = Funded::new();
    let id = f.request(60);
    assert_eq!(f.s.env.auths().len(), 1);
    assert_eq!(f.s.env.auths()[0].0, f.a);
    let expires_at = START + REQUEST_TTL;
    assert_eq!(
        f.s.env.events().all(),
        [PayoutRequested {
            collection_id: f.collection,
            payout_id: id,
            requested_by: f.a.clone(),
            payee: f.payee.clone(),
            amount: 60,
            note: f.s.text("Hall"),
            expires_at,
        }
        .to_xdr(&f.s.env, &f.s.client.address)]
    );

    let payout = f.s.client.get_payout(&id);
    assert_eq!(payout.status, PayoutStatus::Pending);
    assert_eq!((payout.approved_by, payout.payable_at), (None, None));
    assert_eq!((payout.amount, payout.expires_at), (60, expires_at));
    assert_eq!(
        (payout.requested_by, payout.payee),
        (f.a.clone(), f.payee.clone())
    );
    assert_eq!((f.held(), f.s.balance(&f.payee)), (100, 0));
}

#[test]
fn a_second_officer_starts_the_wait_and_no_money_moves() {
    let f = Funded::new();
    let id = f.request(60);
    f.s.set_time(START + 5);
    f.s.client.approve_payout(&f.b, &id);
    assert_eq!(f.s.env.auths().len(), 1);
    assert_eq!(f.s.env.auths()[0].0, f.b);
    let payable_at = START + 5 + NOTICE;
    assert_eq!(
        f.s.env.events().all(),
        [PayoutApproved {
            collection_id: f.collection,
            payout_id: id,
            approved_by: f.b.clone(),
            payable_at,
            expires_at: payable_at + REQUEST_TTL,
        }
        .to_xdr(&f.s.env, &f.s.client.address)]
    );

    let payout = f.s.client.get_payout(&id);
    assert_eq!(payout.status, PayoutStatus::Approved);
    assert_eq!(payout.approved_by, Some(f.b.clone()));
    assert_eq!(payout.payable_at, Some(payable_at));
    assert_eq!(payout.expires_at, payable_at + REQUEST_TTL);
    assert_eq!(f.live(), Some(id));
    assert_eq!((f.held(), f.s.balance(&f.payee)), (100, 0));
    assert_eq!(f.try_approve(&f.c, id), Err(Error::PayoutNotPending));
}

#[test]
fn anyone_can_pay_it_out_once_the_wait_is_over() {
    let f = Funded::new();
    let id = f.request(60);
    assert_eq!(f.try_execute(id), Err(Error::PayoutNotApproved));
    f.s.client.approve_payout(&f.b, &id);
    f.s.env.set_auths(&[]);
    for early in [START, START + NOTICE - 1] {
        f.s.set_time(early);
        assert_eq!(f.try_execute(id), Err(Error::PayoutNotReady));
    }
    assert_eq!(f.s.balance(&f.payee), 0);

    f.s.set_time(START + NOTICE);
    assert_eq!(f.s.client.execute_payout(&id), PayoutStatus::Executed);
    let event = PayoutExecuted {
        collection_id: f.collection,
        payout_id: id,
        approved_by: f.b.clone(),
        payee: f.payee.clone(),
        amount: 60,
    }
    .to_xdr(&f.s.env, &f.s.client.address);
    assert_eq!(
        f.s.env
            .events()
            .all()
            .filter_by_contract(&f.s.client.address),
        [event]
    );

    assert_eq!(f.s.client.get_payout(&id).status, PayoutStatus::Executed);
    assert_eq!((f.held(), f.s.balance(&f.payee)), (40, 60));
    assert_eq!(f.s.balance(&f.s.client.address), 40);
    assert_eq!(f.live(), None);
    assert_eq!(f.try_execute(id), Err(Error::PayoutNotApproved));
    assert_eq!(f.try_execute(99), Err(Error::PayoutNotFound));
    assert_eq!(f.s.balance(&f.payee), 60);
}

#[test]
fn an_approved_payout_can_be_paid_up_to_its_last_second() {
    let last = START + NOTICE + REQUEST_TTL;
    for (time, expected) in [
        (last, Ok(PayoutStatus::Executed)),
        (last + 1, Err(Error::RequestExpired)),
    ] {
        let f = Funded::new();
        let id = f.request(60);
        f.s.client.approve_payout(&f.b, &id);
        f.s.set_time(time);
        assert_eq!(f.try_execute(id), expected);
        assert_eq!(f.held(), if expected.is_ok() { 40 } else { 100 });
    }
}

#[test]
fn only_one_approved_payout_is_live_at_a_time() {
    let f = Funded::new();
    let (first, second) = (f.request(10), f.request(10));
    f.s.client.approve_payout(&f.b, &first);
    assert_eq!(f.try_approve(&f.b, second), Err(Error::PayoutAlreadyLive));

    // Another collection has its own slot.
    let group = f.s.client.get_collection(&f.collection).collection.group_id;
    let other = f.s.save_collection(group, 10, 10);
    let elsewhere =
        f.s.client
            .request_payout(&f.a, &other, &f.payee, &10, &f.s.text("Cake"));
    assert_eq!(f.try_approve(&f.b, elsewhere), Ok(()));
    assert_eq!(f.live(), Some(first));

    // Paid.
    f.s.set_time(START + NOTICE);
    assert_eq!(f.try_execute(first), Ok(PayoutStatus::Executed));
    assert_eq!(f.try_approve(&f.b, second), Ok(()));
    // Cancelled.
    let third = f.request(10);
    assert_eq!(f.try_approve(&f.b, third), Err(Error::PayoutAlreadyLive));
    f.s.client.cancel_payout(&second);
    assert_eq!(f.live(), None);
    assert_eq!(f.try_approve(&f.b, third), Ok(()));
    // Expired.
    f.s.set_time(START + 2 * NOTICE + REQUEST_TTL);
    let fourth = f.request(10);
    assert_eq!(f.try_approve(&f.b, fourth), Err(Error::PayoutAlreadyLive));
    f.s.set_time(START + 2 * NOTICE + REQUEST_TTL + 1);
    assert_eq!(f.try_approve(&f.b, fourth), Ok(()));
    assert_eq!(f.live(), Some(fourth));
}

#[test]
fn cancelling_an_expired_payout_does_not_hide_the_live_one() {
    let f = Funded::new();
    let old = f.request(10);
    f.s.client.approve_payout(&f.b, &old);
    f.s.set_time(START + NOTICE + REQUEST_TTL + 1);
    let live = f.request(100);
    f.s.client.approve_payout(&f.b, &live);

    f.s.client.cancel_payout(&old);
    assert_eq!(f.live(), Some(live));
    let next = f.request(10);
    assert_eq!(f.try_approve(&f.b, next), Err(Error::PayoutAlreadyLive));
}

#[test]
fn a_payout_fails_if_either_officer_was_replaced_during_the_wait() {
    for replace_requester in [true, false] {
        let f = Funded::new();
        let (id, next) = (f.request(60), f.request(60));
        f.s.client.approve_payout(&f.b, &id);
        let (old, other) = if replace_requester {
            (&f.a, &f.b)
        } else {
            (&f.b, &f.a)
        };
        f.replace(old, other, &f.c);

        assert_eq!(f.try_execute(id), Err(Error::PayoutNotReady));
        f.s.set_time(START + NOTICE);
        assert_eq!(f.s.client.execute_payout(&id), PayoutStatus::Failed);
        assert_eq!(
            f.s.env.events().all(),
            [PayoutFailed {
                collection_id: f.collection,
                payout_id: id,
            }
            .to_xdr(&f.s.env, &f.s.client.address)]
        );
        assert_eq!(f.s.client.get_payout(&id).status, PayoutStatus::Failed);
        assert_eq!((f.held(), f.s.balance(&f.payee)), (100, 0));
        assert_eq!(f.try_execute(id), Err(Error::PayoutNotApproved));
        assert_eq!(
            f.s.client.try_cancel_payout(&id),
            Err(Ok(Error::PayoutNotPending))
        );

        // The slot is free again.
        assert_eq!(f.live(), None);
        if !replace_requester {
            assert_eq!(f.try_approve(&f.c, next), Ok(()));
        }
    }
}

#[test]
fn replacing_the_third_officer_does_not_stop_a_payout() {
    let f = Funded::new();
    let id = f.request(60);
    f.s.client.approve_payout(&f.b, &id);
    f.replace(&f.c, &f.a, &f.b);
    f.s.set_time(START + NOTICE);
    assert_eq!(f.try_execute(id), Ok(PayoutStatus::Executed));
}

#[test]
fn the_requester_and_the_payee_cannot_approve() {
    let f = Funded::new();
    let to_b =
        f.s.client
            .request_payout(&f.a, &f.collection, &f.b, &10, &f.s.text("Refreshments"));
    assert_eq!(f.try_approve(&f.a, to_b), Err(Error::ApproverNotAllowed));
    assert_eq!(f.try_approve(&f.b, to_b), Err(Error::ApproverNotAllowed));
    assert_eq!(f.try_approve(&f.c, to_b), Ok(()));
    f.s.set_time(START + NOTICE);
    assert_eq!(f.try_execute(to_b), Ok(PayoutStatus::Executed));
    assert_eq!(f.s.balance(&f.b), 10);
}

#[test]
fn open_and_failed_collections_cannot_be_spent() {
    let f = Funded::new();
    let (group, officers) = f.s.save_group(3);
    let short = f.s.save_collection(group, 100, 99);
    let officer = officers.get_unchecked(0);

    let request = || f.try_request(&officer, short, &f.payee, 10, "Hall");
    assert_eq!(request(), Err(Error::NotFunded));
    f.s.set_time(START + 8 * DAY_IN_SECONDS);
    assert_eq!(request(), Err(Error::NotFunded));
}

#[test]
fn a_request_is_checked() {
    let f = Funded::new();
    let outsider = Address::generate(&f.s.env);
    let contract = &f.s.client.address;
    let (a, id, payee) = (&f.a, f.collection, &f.payee);

    assert_eq!(
        f.try_request(&outsider, id, payee, 10, "n"),
        Err(Error::NotOfficer)
    );
    assert_eq!(
        f.try_request(a, 99, payee, 10, "n"),
        Err(Error::CollectionNotFound)
    );
    assert_eq!(f.try_request(a, id, payee, 0, "n"), Err(Error::BadAmount));
    assert_eq!(f.try_request(a, id, payee, -1, "n"), Err(Error::BadAmount));
    assert_eq!(
        f.try_request(a, id, payee, 101, "n"),
        Err(Error::InsufficientBalance)
    );
    assert_eq!(
        f.try_request(a, id, contract, 10, "n"),
        Err(Error::BadPayee)
    );
    assert_eq!(
        f.try_request(a, id, payee, 10, TEXT_65),
        Err(Error::TooLong)
    );
    assert_eq!(f.try_request(a, id, payee, 100, &TEXT_65[..64]), Ok(()));
}

#[test]
fn only_an_officer_of_the_same_group_can_approve() {
    let f = Funded::new();
    let (_, others) = f.s.save_group(3);
    let id = f.request(10);
    assert_eq!(
        f.try_approve(&others.get_unchecked(0), id),
        Err(Error::NotOfficer)
    );
    assert_eq!(f.try_approve(&f.b, 99), Err(Error::PayoutNotFound));
    assert_eq!(f.held(), 100);
}

#[test]
fn two_requests_over_the_balance_cannot_both_go_through() {
    let f = Funded::new();
    let (first, second) = (f.request(60), f.request(60));
    assert_eq!(f.try_approve(&f.b, first), Ok(()));
    f.s.set_time(START + NOTICE);
    assert_eq!(f.try_execute(first), Ok(PayoutStatus::Executed));
    assert_eq!(f.try_approve(&f.b, second), Err(Error::InsufficientBalance));
    assert_eq!((f.held(), f.s.balance(&f.payee)), (40, 60));
}

#[test]
fn one_collection_cannot_spend_anothers_money() {
    let f = Funded::new();
    let group = f.s.client.get_collection(&f.collection).collection.group_id;
    let small = f.s.save_collection(group, 10, 10);

    assert_eq!(
        f.try_request(&f.a, small, &f.payee, 11, "Hall"),
        Err(Error::InsufficientBalance)
    );
    let id =
        f.s.client
            .request_payout(&f.a, &small, &f.payee, &10, &f.s.text("Hall"));
    f.s.client.approve_payout(&f.b, &id);
    f.s.set_time(START + NOTICE);
    f.s.client.execute_payout(&id);
    assert_eq!(f.s.client.get_collection(&small).collection.balance, 0);
    assert_eq!(f.held(), 100);
    assert_eq!(f.s.balance(&f.s.client.address), 100);
}

#[test]
fn a_request_can_be_approved_up_to_its_last_second() {
    let f = Funded::new();
    let (first, second) = (f.request(10), f.request(10));
    f.s.set_time(START + REQUEST_TTL);
    assert_eq!(f.try_approve(&f.b, first), Ok(()));
    f.s.client.cancel_payout(&first);
    f.s.set_time(START + REQUEST_TTL + 1);
    assert_eq!(f.try_approve(&f.b, second), Err(Error::RequestExpired));
}

#[test]
fn cancelling_takes_the_requesters_signature() {
    let f = Funded::new();
    let id = f.request(10);
    f.s.client.cancel_payout(&id);
    // The signature asked for is the requester's, whoever sends the call.
    assert_eq!(f.s.env.auths().len(), 1);
    assert_eq!(f.s.env.auths()[0].0, f.a);
    assert_eq!(
        f.s.env.events().all(),
        [PayoutCancelled {
            collection_id: f.collection,
            payout_id: id,
        }
        .to_xdr(&f.s.env, &f.s.client.address)]
    );

    assert_eq!(f.s.client.get_payout(&id).status, PayoutStatus::Cancelled);
    assert_eq!(f.try_approve(&f.b, id), Err(Error::PayoutNotPending));
    assert_eq!(
        f.s.client.try_cancel_payout(&id),
        Err(Ok(Error::PayoutNotPending))
    );
    assert_eq!(
        f.s.client.try_cancel_payout(&99),
        Err(Ok(Error::PayoutNotFound))
    );
}

#[test]
fn a_replaced_officers_request_cannot_be_approved() {
    let f = Funded::new();
    let id = f.request(10);
    f.replace(&f.a, &f.b, &f.c);

    assert_eq!(f.try_approve(&f.b, id), Err(Error::NotOfficer));
    assert_eq!(f.held(), 100);
}

#[test]
fn every_write_needs_a_signature() {
    let f = Funded::new();
    let id = f.request(10);
    f.s.env.set_auths(&[]);

    let note = f.s.text("Hall");
    let request =
        f.s.client
            .try_request_payout(&f.a, &f.collection, &f.payee, &10, &note);
    assert!(matches!(request, Err(Err(_))));
    assert!(matches!(
        f.s.client.try_approve_payout(&f.b, &id),
        Err(Err(_))
    ));
    assert!(matches!(f.s.client.try_cancel_payout(&id), Err(Err(_))));
    assert_eq!(f.s.client.get_payout(&id).status, PayoutStatus::Pending);
}
