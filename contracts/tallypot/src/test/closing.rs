//! Tests for collections that close because too many payers left.

use soroban_sdk::testutils::Events as _;
use soroban_sdk::Event as _;

use super::chip_back::Pot;
use super::common::{NOTICE, START};
use crate::errors::Error;
use crate::events::{ChippedBack, CollectionClosed, Refunded};
use crate::types::CollectionStatus::{self, Closed, Funded};
use crate::types::{PayoutStatus, DAY_IN_SECONDS, REQUEST_TTL};

impl Pot {
    fn status(&self) -> CollectionStatus {
        self.s.client.get_collection(&self.collection).status
    }

    fn try_request(&self, amount: i128) -> Result<(), Error> {
        let note = self.s.text("Hall");
        self.s
            .client
            .try_request_payout(&self.a, &self.collection, &self.payee, &amount, &note)
            .map(|_| ())
            .map_err(|e| e.unwrap())
    }

    /// Refunds a member and returns what they got.
    fn refund(&self, member: u32) -> Result<i128, Error> {
        let member = self.members.get_unchecked(member);
        let before = self.s.balance(&member);
        self.s
            .client
            .try_refund(&self.collection, &member)
            .map(|_| self.s.balance(&member) - before)
            .map_err(|e| e.unwrap())
    }
}

/// What happened in a real test: 5 paid 10, one left, the payout of 50 failed, and
/// the officers then took the other 40.
#[test]
fn officers_cannot_take_the_rest_after_one_member_leaves() {
    let p = Pot::new(5);
    let earlier = p.request(40);
    let theft = p.approved(50);
    assert_eq!(p.chip_back(0), Ok(10));
    let contract = &p.s.client.address;
    assert_eq!(
        p.s.env.events().all().filter_by_contract(contract),
        [
            ChippedBack {
                collection_id: p.collection,
                member: p.members.get_unchecked(0),
                amount: 10,
            }
            .to_xdr(&p.s.env, contract),
            CollectionClosed {
                collection_id: p.collection,
                balance: 40,
            }
            .to_xdr(&p.s.env, contract)
        ]
    );
    assert_eq!((p.status(), p.held()), (Closed, 40));

    // The second try, asked for before or after it closed.
    assert_eq!(p.try_request(40), Err(Error::CollectionClosed));
    assert_eq!(
        p.s.client.try_approve_payout(&p.b, &earlier),
        Err(Ok(Error::CollectionClosed))
    );

    // Everyone else gets their money back, though they did nothing.
    p.s.env.set_auths(&[]);
    for (member, left) in [(1, 30), (2, 20), (3, 10), (4, 0)] {
        p.s.client
            .refund(&p.collection, &p.members.get_unchecked(member));
        assert_eq!(
            p.s.env.events().all().filter_by_contract(contract),
            [Refunded {
                collection_id: p.collection,
                member: p.members.get_unchecked(member),
                amount: 10,
            }
            .to_xdr(&p.s.env, contract)]
        );
        assert_eq!(p.s.balance(&p.members.get_unchecked(member)), 10);
        assert_eq!(p.held(), left);
    }

    p.s.set_time(START + NOTICE);
    assert_eq!(p.s.client.execute_payout(&theft), PayoutStatus::Failed);
    assert_eq!(p.s.balance(&p.payee), 0);
    assert_eq!(p.status(), Closed);
}

#[test]
fn a_waiting_payout_is_never_sent_even_if_it_still_fits() {
    let p = Pot::new(5);
    let id = p.approved(10);
    assert_eq!(p.chip_back(0), Ok(10));
    // Refunds do not have to wait for it.
    assert_eq!(p.refund(1), Ok(10));
    assert_eq!(
        p.s.client.try_execute_payout(&id),
        Err(Ok(Error::PayoutNotReady))
    );
    p.s.set_time(START + NOTICE);
    assert_eq!(p.s.client.execute_payout(&id), PayoutStatus::Failed);
    assert_eq!((p.held(), p.s.balance(&p.payee)), (30, 0));
    let c = p.s.client.get_collection(&p.collection).collection;
    assert_eq!(c.approved_payout, None);
    assert_eq!(p.refund(2), Ok(10));
}

#[test]
fn a_cancelled_or_expired_payout_does_not_stop_the_refunds() {
    for cancel in [true, false] {
        let p = Pot::new(3);
        let id = p.approved(10);
        assert_eq!(p.chip_back(0), Ok(10));
        if cancel {
            p.s.client.cancel_payout(&id);
        } else {
            p.s.set_time(START + NOTICE + REQUEST_TTL + 1);
        }
        assert_eq!(p.try_request(10), Err(Error::CollectionClosed));
        assert_eq!(p.refund(1), Ok(10));
        assert_eq!(p.chip_back(2), Ok(10));
        assert_eq!((p.held(), p.status()), (0, Closed));
    }
}

#[test]
fn it_stays_open_while_the_payers_still_in_meet_the_target() {
    let p = Pot::with_target(7, 50);
    let id = p.approved(50);
    assert_eq!((p.chip_back(0), p.status()), (Ok(10), Funded));
    assert_eq!((p.chip_back(1), p.status()), (Ok(10), Funded));
    assert_eq!(p.refund(2), Err(Error::NotRefundable));
    p.s.set_time(START + NOTICE);
    assert_eq!(p.s.client.execute_payout(&id), PayoutStatus::Executed);
    // Spending does not close it.
    assert_eq!((p.held(), p.status()), (0, Funded));
    assert_eq!(p.refund(2), Err(Error::NotRefundable));
}

#[test]
fn a_target_that_is_not_a_multiple_of_the_payment_is_rounded_up() {
    // 25 needs three payments of 10.
    for (payers, expected) in [(3, Closed), (4, Funded)] {
        let p = Pot::with_target(payers, 25);
        p.approved(10);
        assert_eq!(p.chip_back(0), Ok(10));
        assert_eq!(p.status(), expected);
    }
}

#[test]
fn a_payment_after_the_target_lets_one_more_member_leave() {
    let p = Pot::new(5);
    p.approved(50);
    p.s.client.pay(&p.members.get_unchecked(5), &p.collection);
    assert_eq!((p.chip_back(0), p.status()), (Ok(10), Funded));
    assert_eq!((p.chip_back(1), p.status()), (Ok(10), Closed));
    assert_eq!(p.refund(5), Ok(10));
    assert_eq!(p.held(), 30);
}

#[test]
fn nobody_can_pay_to_open_it_again() {
    let p = Pot::new(5);
    p.approved(50);
    assert_eq!(p.chip_back(0), Ok(10));
    for time in [START, START + 8 * DAY_IN_SECONDS] {
        p.s.set_time(time);
        for member in [0, 5] {
            assert_eq!(
                p.s.client
                    .try_pay(&p.members.get_unchecked(member), &p.collection),
                Err(Ok(Error::CollectionClosed))
            );
        }
        assert_eq!((p.status(), p.held()), (Closed, 40));
    }
}

#[test]
fn money_already_spent_is_shared_equally_and_the_last_takes_the_rest() {
    let p = Pot::new(5);
    p.spend(23);
    p.approved(27);
    // 27 between 5, then 22 between 4, 17 between 3, 12 between 2.
    assert_eq!((p.chip_back(0), p.status()), (Ok(5), Closed));
    assert_eq!(p.refund(1), Ok(5));
    assert_eq!(p.refund(2), Ok(5));
    assert_eq!(p.refund(3), Ok(6));
    assert_eq!(p.refund(4), Ok(6));
    assert_eq!((p.held(), p.s.balance(&p.payee)), (0, 23));
}

#[test]
fn a_share_can_round_down_to_nothing() {
    let p = Pot::new(3);
    p.spend(29);
    p.approved(1);
    assert_eq!((p.chip_back(0), p.status()), (Ok(0), Closed));
    assert_eq!((p.refund(1), p.refund(2)), (Ok(0), Ok(1)));
    assert_eq!(p.refund(1), Err(Error::AlreadyRefunded));
    assert_eq!(p.held(), 0);
}

#[test]
fn a_chip_back_just_after_it_closed_still_works() {
    let p = Pot::new(4);
    p.approved(40);
    assert_eq!((p.chip_back(0), p.status()), (Ok(10), Closed));
    assert_eq!(p.chip_back(1), Ok(10));
    // It closes, and says so, only once.
    let contract = &p.s.client.address;
    assert_eq!(
        p.s.env.events().all().filter_by_contract(contract),
        [ChippedBack {
            collection_id: p.collection,
            member: p.members.get_unchecked(1),
            amount: 10,
        }
        .to_xdr(&p.s.env, contract)]
    );
    assert_eq!((p.refund(2), p.chip_back(3)), (Ok(10), Ok(10)));
    assert_eq!((p.held(), p.status()), (0, Closed));
}

#[test]
fn nobody_is_paid_twice_or_for_someone_else() {
    let p = Pot::new(4);
    p.approved(40);
    assert_eq!(p.chip_back(0), Ok(10));
    assert_eq!(p.refund(1), Ok(10));

    assert_eq!(p.refund(0), Err(Error::AlreadyLeft));
    assert_eq!(p.chip_back(0), Err(Error::AlreadyLeft));
    assert_eq!(p.refund(1), Err(Error::AlreadyRefunded));
    assert_eq!(p.chip_back(1), Err(Error::AlreadyRefunded));
    assert_eq!(p.refund(4), Err(Error::NotPaid));
    assert_eq!(p.chip_back(4), Err(Error::NotPaid));
    assert_eq!(
        p.s.client.try_refund(&p.collection, &p.a),
        Err(Ok(Error::NotPaid))
    );
    p.s.env.set_auths(&[]);
    let unsigned =
        p.s.client
            .try_chip_back(&p.members.get_unchecked(2), &p.collection);
    assert!(matches!(unsigned, Err(Err(_))));

    assert_eq!(p.held(), 20);
    let rows = p.s.client.get_payments(&p.collection, &0, &20);
    let row = rows.get_unchecked(1);
    assert_eq!((row.refunded, row.chipped_back), (true, None));
}

#[test]
fn closing_one_collection_leaves_the_others_alone() {
    let p = Pot::new(3);
    let group = p.s.client.get_collection(&p.collection).collection.group_id;
    let other = p.s.save_collection(group, 50, 50);
    p.approved(30);
    p.s.client
        .chip_back(&p.members.get_unchecked(0), &p.collection);
    for member in [1, 2] {
        p.s.client
            .refund(&p.collection, &p.members.get_unchecked(member));
    }
    let info = p.s.client.get_collection(&other);
    assert_eq!((info.status, info.collection.balance), (Funded, 50));
    assert_eq!(p.s.balance(&p.s.client.address), 50);
}
