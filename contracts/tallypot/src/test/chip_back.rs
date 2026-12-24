//! Tests for `chip_back`. `closing.rs` covers what happens when too many leave.

use soroban_sdk::testutils::Events as _;
use soroban_sdk::{Address, Event as _, Vec};

use super::common::{Setup, NOTICE, START};
use crate::errors::Error;
use crate::events::ChippedBack;
use crate::types::{PayoutStatus, DAY_IN_SECONDS, REQUEST_TTL};

/// A collection of 10 each, paid by every member but the last.
pub struct Pot {
    pub s: Setup,
    pub collection: u32,
    pub a: Address,
    pub b: Address,
    pub members: Vec<Address>,
    pub payee: Address,
}

impl Pot {
    /// The target needs every payer, so the first one to leave closes it.
    pub fn new(payers: u32) -> Self {
        Self::with_target(payers, i128::from(payers) * 10)
    }

    pub fn with_target(payers: u32, target: i128) -> Self {
        let s = Setup::new();
        let (group, officers) = s.save_group(3);
        let mut members = Vec::new(&s.env);
        for _ in 0..=payers {
            members.push_back(s.save_member(group, 10));
        }
        let collection = s.save_collection(group, target, 0);
        for member in members.iter().take(payers as usize) {
            s.client.pay(&member, &collection);
        }
        let payee = s.user(0);
        Self {
            s,
            collection,
            a: officers.get_unchecked(0),
            b: officers.get_unchecked(1),
            members,
            payee,
        }
    }

    pub fn request(&self, amount: i128) -> u32 {
        let note = self.s.text("Hall");
        self.s
            .client
            .request_payout(&self.a, &self.collection, &self.payee, &amount, &note)
    }

    pub fn approved(&self, amount: i128) -> u32 {
        let id = self.request(amount);
        self.s.client.approve_payout(&self.b, &id);
        id
    }

    /// Pays out `amount` and returns the time it was paid.
    pub fn spend(&self, amount: i128) -> u64 {
        let id = self.approved(amount);
        let time = self.s.env.ledger().timestamp() + NOTICE;
        self.s.set_time(time);
        assert_eq!(self.s.client.execute_payout(&id), PayoutStatus::Executed);
        time
    }

    pub fn chip_back(&self, member: u32) -> Result<i128, Error> {
        self.s
            .client
            .try_chip_back(&self.members.get_unchecked(member), &self.collection)
            .map(|share| share.unwrap())
            .map_err(|e| e.unwrap())
    }

    pub fn held(&self) -> i128 {
        let held = self
            .s
            .client
            .get_collection(&self.collection)
            .collection
            .balance;
        assert_eq!(held, self.s.balance(&self.s.client.address));
        held
    }
}

#[test]
fn a_member_takes_their_share_back_and_is_recorded_as_gone() {
    let p = Pot::with_target(3, 20);
    p.approved(30);
    let leaver = p.members.get_unchecked(1);
    assert_eq!(p.s.client.chip_back(&leaver, &p.collection), 10);
    assert_eq!(p.s.env.auths().len(), 1);
    assert_eq!(p.s.env.auths()[0].0, leaver);
    assert_eq!(
        p.s.env
            .events()
            .all()
            .filter_by_contract(&p.s.client.address),
        [ChippedBack {
            collection_id: p.collection,
            member: leaver.clone(),
            amount: 10,
        }
        .to_xdr(&p.s.env, &p.s.client.address)]
    );

    assert_eq!((p.s.balance(&leaver), p.held()), (10, 20));
    let c = p.s.client.get_collection(&p.collection).collection;
    assert_eq!((c.total, c.left), (30, 1));
    let rows = p.s.client.get_payments(&p.collection, &0, &20);
    let row = rows.get_unchecked(1);
    assert_eq!(
        (row.paid_at, row.refunded, row.chipped_back),
        (Some(START), false, Some(10))
    );
    assert_eq!(rows.get_unchecked(0).chipped_back, None);
}

#[test]
fn one_member_leaving_defeats_a_payout_of_everything() {
    let p = Pot::with_target(3, 20);
    let id = p.approved(30);
    assert_eq!(p.chip_back(0), Ok(10));
    p.s.set_time(START + NOTICE);
    assert_eq!(p.s.client.execute_payout(&id), PayoutStatus::Failed);
    assert_eq!(p.s.client.get_payout(&id).status, PayoutStatus::Failed);
    assert_eq!((p.held(), p.s.balance(&p.payee)), (20, 0));

    // The target is still met and the slot is free, so the rest can be spent after a
    // new wait.
    p.approved(20);
}

#[test]
fn a_smaller_payout_goes_through_until_too_many_leave() {
    for (leavers, expected) in [(2, PayoutStatus::Executed), (3, PayoutStatus::Failed)] {
        let p = Pot::with_target(5, 20);
        let id = p.approved(30);
        for member in 0..leavers {
            assert_eq!(p.chip_back(member), Ok(10));
        }
        p.s.set_time(START + NOTICE);
        assert_eq!(p.s.client.execute_payout(&id), expected);
        let paid = expected == PayoutStatus::Executed;
        assert_eq!(p.s.balance(&p.payee), if paid { 30 } else { 0 });
        assert_eq!(p.held(), if paid { 0 } else { 20 });
    }
}

#[test]
fn shares_after_spending_round_down_and_the_last_takes_the_rest() {
    let p = Pot::new(3);
    p.spend(10);
    p.approved(1);
    // 20 left between 3, then 14 between 2, then all of it.
    assert_eq!(p.chip_back(0), Ok(6));
    assert_eq!(p.chip_back(1), Ok(7));
    assert_eq!(p.chip_back(2), Ok(7));
    assert_eq!(p.held(), 0);
}

#[test]
fn a_late_payer_shares_what_was_already_spent() {
    let p = Pot::new(3);
    p.spend(27);
    let late = p.members.get_unchecked(3);
    p.s.client.pay(&late, &p.collection);
    p.approved(1);
    // 3 were left and the late payer added 10, so everyone's share is 13 / 4.
    assert_eq!(p.chip_back(3), Ok(3));
    assert_eq!(p.chip_back(0), Ok(3));
    assert_eq!(p.chip_back(1), Ok(3));
    assert_eq!(p.chip_back(2), Ok(4));
    assert_eq!(p.held(), 0);
}

#[test]
fn nobody_can_pay_in_after_everyone_left() {
    let p = Pot::new(2);
    let id = p.approved(20);
    assert_eq!((p.chip_back(0), p.chip_back(1)), (Ok(10), Ok(10)));
    assert_eq!(
        p.s.client
            .try_pay(&p.members.get_unchecked(2), &p.collection),
        Err(Ok(Error::CollectionClosed))
    );
    assert_eq!(p.held(), 0);
    p.s.set_time(START + NOTICE);
    assert_eq!(p.s.client.execute_payout(&id), PayoutStatus::Failed);
}

#[test]
fn a_member_can_leave_only_once_and_cannot_pay_again() {
    let p = Pot::with_target(3, 20);
    p.approved(30);
    let leaver = p.members.get_unchecked(0);
    assert_eq!(p.chip_back(0), Ok(10));
    assert_eq!(p.chip_back(0), Err(Error::AlreadyLeft));
    assert_eq!(
        p.s.client.try_pay(&leaver, &p.collection),
        Err(Ok(Error::AlreadyPaid))
    );
    p.s.set_time(START + 8 * DAY_IN_SECONDS);
    assert_eq!(
        p.s.client.try_refund(&p.collection, &leaver),
        Err(Ok(Error::NotRefundable))
    );
    assert_eq!(p.held(), 20);
}

#[test]
fn only_payers_can_chip_back() {
    let p = Pot::new(3);
    p.approved(30);
    assert_eq!(p.chip_back(3), Err(Error::NotPaid));
    assert_eq!(
        p.s.client.try_chip_back(&p.a, &p.collection),
        Err(Ok(Error::NotPaid))
    );
    assert_eq!(
        p.s.client.try_chip_back(&p.members.get_unchecked(0), &99),
        Err(Ok(Error::CollectionNotFound))
    );
    p.s.env.set_auths(&[]);
    let unsigned =
        p.s.client
            .try_chip_back(&p.members.get_unchecked(0), &p.collection);
    assert!(matches!(unsigned, Err(Err(_))));
    assert_eq!(p.held(), 30);
}

#[test]
fn chipping_back_needs_a_live_approved_payout() {
    let p = Pot::with_target(6, 20);
    let refused = Err(Error::NoLivePayout);
    assert_eq!(p.chip_back(0), refused);
    let first = p.request(10);
    assert_eq!(p.chip_back(0), refused);
    p.s.client.approve_payout(&p.b, &first);
    assert_eq!(p.chip_back(0), Ok(10));

    p.s.client.cancel_payout(&first);
    assert_eq!(p.chip_back(1), refused);

    // Still allowed after the wait, until the money is sent.
    let paid = p.approved(10);
    p.s.set_time(START + NOTICE);
    assert_eq!(p.chip_back(1), Ok(10));
    p.s.client.execute_payout(&paid);
    assert_eq!(p.chip_back(2), refused);

    // 30 is left between 4. One leaves with 7, so 30 can no longer be paid.
    let failed = p.approved(30);
    assert_eq!(p.chip_back(2), Ok(7));
    p.s.set_time(START + 2 * NOTICE);
    assert_eq!(p.s.client.execute_payout(&failed), PayoutStatus::Failed);
    assert_eq!(p.chip_back(3), refused);

    p.approved(10);
    let last = START + 3 * NOTICE + REQUEST_TTL;
    p.s.set_time(last);
    assert_eq!(p.chip_back(3), Ok(7));
    p.s.set_time(last + 1);
    assert_eq!(p.chip_back(4), refused);
}

#[test]
fn cancelling_an_expired_payout_does_not_take_the_exit_away() {
    let p = Pot::new(3);
    let old = p.approved(10);
    p.s.set_time(START + NOTICE + REQUEST_TTL + 1);
    p.approved(30);
    p.s.client.cancel_payout(&old);
    assert_eq!(p.chip_back(0), Ok(10));
}

#[test]
fn leaving_one_collection_leaves_the_others_alone() {
    let p = Pot::new(3);
    let group = p.s.client.get_collection(&p.collection).collection.group_id;
    let other = p.s.save_collection(group, 50, 50);
    p.approved(30);
    p.s.client
        .chip_back(&p.members.get_unchecked(0), &p.collection);
    let c = p.s.client.get_collection(&other).collection;
    assert_eq!((c.balance, c.left), (50, 0));
    assert_eq!(p.s.balance(&p.s.client.address), 70);
}
