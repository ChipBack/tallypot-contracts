//! Full funded and failed paths, using only the public functions.

extern crate std;

use soroban_sdk::testutils::Address as _;
use soroban_sdk::{vec, Address, InvokeError, Vec};

use super::common::{Setup, NOTICE, START};
use crate::errors::Error;
use crate::types::{
    CollectionStatus::{Closed, Failed, Funded, Open},
    PayoutStatus, DAY_IN_SECONDS, REQUEST_TTL,
};

const DEADLINE: u64 = START + 7 * DAY_IN_SECONDS;

/// Checks the spec's invariants on `collections`, which must be every collection
/// in the contract. `payouts` are all the payouts ever requested.
fn check_invariants(s: &Setup, collections: &[u32], payouts: &[u32]) {
    let mut held = 0;
    let payouts: std::vec::Vec<_> = payouts
        .iter()
        .map(|p| (*p, s.client.get_payout(p)))
        .collect();
    for &id in collections {
        let info = s.client.get_collection(&id);
        let c = info.collection;
        let (mut paid, mut refunds, mut chipped_back, mut left) = (0, 0, 0, 0);
        for row in s.client.get_payments(&id, &0, &20).iter() {
            paid += if row.paid_at.is_some() { c.amount } else { 0 };
            refunds += i128::from(row.refunded);
            if let Some(share) = row.chipped_back {
                // Nobody gets more than they paid, or both a refund and a share.
                assert!((0..=c.amount).contains(&share));
                assert!(row.paid_at.is_some() && !row.refunded);
                chipped_back += share;
                left += 1;
            }
        }
        let spent: i128 = payouts
            .iter()
            .map(|(_, p)| p)
            .filter(|p| p.collection_id == id && p.status == PayoutStatus::Executed)
            .map(|p| p.amount)
            .sum();

        assert_eq!(c.total, paid);
        assert_eq!(i128::from(c.left), left + refunds);
        // What refunds paid out: everything in a failed collection, or shares in a
        // closed one.
        let refunded = paid - spent - chipped_back - c.balance;
        assert!((0..=refunds * c.amount).contains(&refunded));
        assert!(info.status == Closed || refunded == refunds * c.amount);
        // Nobody still in can be owed more than their payment.
        let staying = paid - i128::from(c.left) * c.amount;
        assert!((0..=staying).contains(&c.balance));
        assert_eq!(
            info.status == Closed,
            paid >= c.target && staying < c.target
        );
        // The slot holds an approved payout, and every approved payout that can
        // still be paid holds the slot.
        for (p, payout) in &payouts {
            let approved = payout.collection_id == id && payout.status == PayoutStatus::Approved;
            let expired = s.env.ledger().timestamp() > payout.expires_at;
            if c.approved_payout == Some(*p) {
                assert!(approved);
            } else {
                assert!(!approved || expired);
            }
        }
        let missed = matches!(info.status, Open | Failed);
        assert!(refunds == 0 || !matches!(info.status, Open | Funded));
        assert!(!missed || (spent, left) == (0, 0));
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
    let collection =
        s.client
            .open_collection(&a, &group, &s.text("Hall"), &10, &30, &DEADLINE, &NOTICE);
    for member in members.iter().take(3) {
        s.client.pay(&member, &collection);
        check_invariants(&s, &[collection], &[]);
    }
    assert_eq!(s.client.get_collection(&collection).status, Funded);

    let hall = s.user(0);
    let payout = s
        .client
        .request_payout(&a, &collection, &hall, &25, &s.text("Deposit"));
    check_invariants(&s, &[collection], &[payout]);
    s.client.approve_payout(&b, &payout);
    check_invariants(&s, &[collection], &[payout]);
    assert_eq!(s.balance(&hall), 0);
    s.set_time(START + NOTICE);
    s.client.execute_payout(&payout);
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
    let failing =
        s.client
            .open_collection(&a, &group, &s.text("Hall"), &10, &30, &DEADLINE, &NOTICE);
    let funded =
        s.client
            .open_collection(&a, &group, &s.text("Cake"), &10, &10, &DEADLINE, &NOTICE);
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

#[test]
fn members_who_leave_stop_two_officers_from_taking_the_pot() {
    let s = Setup::new();
    let (group, officers, members) = group(&s, 4);
    let (a, b) = (officers.get_unchecked(0), officers.get_unchecked(1));
    let thief = s.user(0);
    let title = s.text("Hall");
    let collection = s
        .client
        .open_collection(&a, &group, &title, &10, &40, &DEADLINE, &NOTICE);
    for member in members.iter() {
        s.client.pay(&member, &collection);
    }
    let theft = s
        .client
        .request_payout(&a, &collection, &thief, &40, &title);
    s.client.approve_payout(&b, &theft);
    assert_eq!(
        s.client.try_execute_payout(&theft),
        Err(Ok(Error::PayoutNotReady))
    );

    for member in members.iter().take(2) {
        assert_eq!(s.client.chip_back(&member, &collection), 10);
        assert_eq!(s.balance(&member), 10);
        check_invariants(&s, &[collection], &[theft]);
    }
    s.set_time(START + NOTICE);
    assert_eq!(s.client.execute_payout(&theft), PayoutStatus::Failed);
    check_invariants(&s, &[collection], &[theft]);
    assert_eq!(s.balance(&thief), 0);
    assert_eq!(s.client.get_collection(&collection).collection.balance, 20);
}

/// A small generator (xorshift64*) with a fixed seed, so a failure can be repeated.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let high = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32;
        (high % u64::from(limit)) as u32
    }
}

/// Runs random calls against two collections that share a token, and checks the
/// invariants after each one.
#[test]
fn random_calls_never_break_the_invariants() {
    /// Counts a success. A failure must be one of the contract's own errors.
    fn ok<T, C>(done: &mut u32, result: Result<Result<T, C>, Result<Error, InvokeError>>) -> bool {
        let worked = match result {
            Ok(_) => true,
            Err(e) => {
                e.unwrap();
                false
            }
        };
        *done += u32::from(worked);
        worked
    }

    const NAMES: [&str; 10] = [
        "pay",
        "request",
        "approve",
        "execute",
        "fail",
        "cancel",
        "chip back",
        "refund",
        "replace",
        "refund closed",
    ];
    let mut done = [0u32; NAMES.len()];
    let mut random = Random(0x7a11_1e90_7000_0001);
    for _ in 0..12 {
        let s = Setup::new();
        let (group, officers, members) = group(&s, 5);
        let first = officers.get_unchecked(0);
        let payee = s.user(0);
        // 11 does not divide evenly, so shares have to be rounded.
        let collections = [(11, 22), (7, 35)].map(|(amount, target)| {
            s.client.open_collection(
                &first,
                &group,
                &s.text("Random"),
                &amount,
                &target,
                &DEADLINE,
                &NOTICE,
            )
        });
        for member in members.iter() {
            s.mint(&member, 90);
        }
        // Enough to fund the first one, so that spending starts early.
        for member in members.iter().take(2) {
            s.client.pay(&member, &collections[0]);
        }
        let mut payouts = std::vec::Vec::new();
        let mut now = START;

        for _ in 0..70 {
            let officers = s.client.get_group(&group).officers;
            let first = random.below(3);
            let [officer, second, third] =
                [0, 1, 2].map(|n| officers.get_unchecked((first + n) % 3));
            let member = members.get_unchecked(random.below(5));
            let id = collections[random.below(2) as usize];
            // One of the last two, which are the ones likely to be usable.
            let payout = (payouts.len() as u32).saturating_sub(1 + random.below(2));
            match random.below(20) {
                0..=2 => {
                    ok(&mut done[0], s.client.try_pay(&member, &id));
                }
                3..=4 => {
                    let everything = s.client.get_collection(&id).collection.balance;
                    let amount = match random.below(2) {
                        0 => everything,
                        _ => i128::from(random.below(24)) + 1,
                    };
                    let note = s.text("Random");
                    let result = s
                        .client
                        .try_request_payout(&officer, &id, &payee, &amount, &note);
                    if ok(&mut done[1], result) {
                        payouts.push(payouts.len() as u32);
                    }
                }
                5..=6 => {
                    for officer in officers.iter() {
                        ok(&mut done[2], s.client.try_approve_payout(&officer, &payout));
                    }
                }
                7..=8 => {
                    // The approved one if there is one: a random one is rarely ready.
                    let approved = s.client.get_collection(&id).collection.approved_payout;
                    let status = s.client.get_collection(&id).status;
                    match s.client.try_execute_payout(&approved.unwrap_or(payout)) {
                        Ok(Ok(PayoutStatus::Failed)) => done[4] += 1,
                        result => {
                            if ok(&mut done[3], result) && approved.is_some() {
                                assert_eq!(status, Funded);
                            }
                        }
                    }
                }
                9 if random.below(6) == 0 => {
                    ok(&mut done[5], s.client.try_cancel_payout(&payout));
                }
                10..=11 | 15..=17 => {
                    ok(&mut done[6], s.client.try_chip_back(&member, &id));
                }
                12..=13 => {
                    ok(&mut done[7], s.client.try_refund(&id, &member));
                }
                14 if random.below(3) == 0 => {
                    let new = Address::generate(&s.env);
                    s.client
                        .propose_officer_change(&officer, &group, &third, &new);
                    let result = s
                        .client
                        .try_approve_officer_change(&second, &group, &officer, &third, &new);
                    ok(&mut done[8], result);
                }
                _ => {
                    now += match random.below(12) {
                        0 => REQUEST_TTL,
                        1..=5 => NOTICE / 2,
                        _ => NOTICE,
                    };
                    s.set_time(now);
                }
            }
            check_invariants(&s, &collections, &payouts);
        }
        // Nothing is stuck: anyone can empty every collection that cannot be spent.
        s.set_time(now + REQUEST_TTL);
        for id in collections {
            let status = s.client.get_collection(&id).status;
            if !matches!(status, Failed | Closed) {
                continue;
            }
            for member in members.iter() {
                let result = s.client.try_refund(&id, &member);
                ok(&mut done[if status == Closed { 9 } else { 7 }], result);
            }
            check_invariants(&s, &collections, &payouts);
            let info = s.client.get_collection(&id);
            assert_eq!((info.collection.balance, info.status), (0, status));
        }
        for member in members.iter() {
            assert!(s.balance(&member) <= 100);
        }
    }
    for (name, count) in NAMES.iter().zip(done) {
        assert!(count > 0, "{name} never worked");
    }
}
