//! Full funded and failed paths, using only the public functions.

use soroban_sdk::testutils::Address as _;
use soroban_sdk::{vec, Address, Vec};

use super::common::{Setup, START};
use crate::errors::Error;
use crate::types::{CollectionStatus, PayoutStatus, DAY_IN_SECONDS};

const DEADLINE: u64 = START + 7 * DAY_IN_SECONDS;

/// Checks the spec's invariants on `collections`, which must be every collection
/// in the contract. `payouts` are all the payouts ever requested.
fn check_invariants(s: &Setup, collections: &[u32], payouts: &[u32]) {
    let mut held = 0;
    for &id in collections {
        let info = s.client.get_collection(&id);
        let c = info.collection;
        let (mut paid, mut refunded) = (0, 0);
        for row in s.client.get_payments(&id, &0, &20).iter() {
            paid += if row.paid_at.is_some() { c.amount } else { 0 };
            refunded += if row.refunded { c.amount } else { 0 };
        }
        let spent: i128 = payouts
            .iter()
            .map(|p| s.client.get_payout(p))
            .filter(|p| p.collection_id == id && p.status == PayoutStatus::Executed)
            .map(|p| p.amount)
            .sum();

        assert_eq!(c.total, paid);
        assert_eq!(c.balance, paid - refunded - spent);
        assert!(c.balance >= 0);
        assert!(refunded == 0 || info.status == CollectionStatus::Failed);
        assert!(spent == 0 || info.status == CollectionStatus::Funded);
        held += c.balance;
    }
    assert_eq!(held, s.balance(&s.client.address));
}

/// Creates a group of three officers and `count` members holding 10 each.
fn group(s: &Setup, count: u32) -> (u32, Vec<Address>, Vec<Address>) {
    let mut officers = Vec::new(&s.env);
    for _ in 0..3 {
        officers.push_back(Address::generate(&s.env));
    }
    let mut members = Vec::new(&s.env);
    for _ in 0..count {
        members.push_back(s.user(10));
    }
    let first = officers.get_unchecked(0);
    let id = s
        .client
        .create_group(&first, &s.text("Class of 2016"), &s.token, &officers);
    s.client.add_members(&first, &id, &members);
    (id, officers, members)
}

#[test]
fn a_funded_collection_is_spent_by_two_officers() {
    let s = Setup::new();
    let (group, officers, members) = group(&s, 4);
    let (a, b) = (officers.get_unchecked(0), officers.get_unchecked(1));
    let collection = s
        .client
        .open_collection(&a, &group, &s.text("Hall"), &10, &30, &DEADLINE);
    for member in members.iter().take(3) {
        s.client.pay(&member, &collection);
        check_invariants(&s, &[collection], &[]);
    }
    assert_eq!(
        s.client.get_collection(&collection).status,
        CollectionStatus::Funded
    );

    let hall = s.user(0);
    let payout = s
        .client
        .request_payout(&a, &collection, &hall, &25, &s.text("Deposit"));
    check_invariants(&s, &[collection], &[payout]);
    s.client.approve_payout(&b, &payout);
    check_invariants(&s, &[collection], &[payout]);
    assert_eq!(s.balance(&hall), 25);

    // Spending does not turn it into a refundable collection, even after the deadline.
    s.set_time(DEADLINE + 1);
    assert_eq!(
        s.client.try_refund(&collection, &members.get_unchecked(0)),
        Err(Ok(Error::NotRefundable))
    );
    s.client.pay(&members.get_unchecked(3), &collection);
    check_invariants(&s, &[collection], &[payout]);
    assert_eq!(s.client.get_collection(&collection).collection.balance, 15);
}

#[test]
fn a_failed_collection_goes_back_to_its_payers() {
    let s = Setup::new();
    let (group, officers, members) = group(&s, 4);
    let a = officers.get_unchecked(0);
    let hall = s.user(0);
    let failing = s
        .client
        .open_collection(&a, &group, &s.text("Hall"), &10, &30, &DEADLINE);
    let funded = s
        .client
        .open_collection(&a, &group, &s.text("Cake"), &10, &10, &DEADLINE);
    let payers = vec![&s.env, members.get_unchecked(0), members.get_unchecked(1)];
    for payer in payers.iter() {
        s.client.pay(&payer, &failing);
    }
    s.client.pay(&members.get_unchecked(2), &funded);
    let all = [failing, funded];
    check_invariants(&s, &all, &[]);

    let spend = || {
        s.client
            .try_request_payout(&a, &failing, &hall, &10, &s.text("Hall"))
            .map(|_| ())
    };
    assert_eq!(spend(), Err(Ok(Error::NotFunded)));
    s.set_time(DEADLINE + 1);
    assert_eq!(spend(), Err(Ok(Error::NotFunded)));

    for payer in payers.iter() {
        s.client.refund(&failing, &payer);
        assert_eq!(s.balance(&payer), 10);
        check_invariants(&s, &all, &[]);
    }
    assert_eq!(s.client.get_collection(&failing).collection.balance, 0);
    assert_eq!(s.balance(&s.client.address), 10);
}
