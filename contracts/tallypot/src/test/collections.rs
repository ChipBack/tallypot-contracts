//! Tests for `collections.rs`.

use soroban_sdk::testutils::Events as _;
use soroban_sdk::{Address, Env, Event as _, Vec};

use super::common::{Setup, MIN_NOTICE, NOTICE, START};
use crate::errors::Error;
use crate::events::{CollectionOpened, Paid, Refunded};
use crate::types::CollectionStatus::{Failed, Funded, Open};
use crate::types::{MemberPayment, DAY_IN_SECONDS, MAX_DURATION, MAX_NOTICE};
use crate::{Tallypot, TallypotClient};

/// What `Setup::save_collection` uses.
const AMOUNT: i128 = 10;
const DEADLINE: u64 = START + 7 * DAY_IN_SECONDS;

const FUNDS: i128 = 1_000;
const TEXT_65: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn group_with_members(s: &Setup, count: u32) -> (u32, Vec<Address>) {
    let (group, _) = s.save_group(3);
    let mut members = Vec::new(&s.env);
    for _ in 0..count {
        members.push_back(s.save_member(group, FUNDS));
    }
    (group, members)
}

#[test]
fn open_collection_saves_it_and_emits_an_event() {
    let s = Setup::new();
    let (group, officers) = s.save_group(3);
    let officer = officers.get_unchecked(2);
    let id = s.client.open_collection(
        &officer,
        &group,
        &s.text("Hall"),
        &10,
        &300,
        &DEADLINE,
        &NOTICE,
    );
    assert_eq!(s.env.auths()[0].0, officer);
    assert_eq!(
        s.env.events().all(),
        [CollectionOpened {
            group_id: group,
            collection_id: id,
            title: s.text("Hall"),
            amount: 10,
            target: 300,
            deadline: DEADLINE,
            notice: NOTICE,
        }
        .to_xdr(&s.env, &s.client.address)]
    );

    let info = s.client.get_collection(&id);
    assert_eq!(info.status, Open);
    let c = info.collection;
    assert_eq!((c.group_id, c.title), (group, s.text("Hall")));
    assert_eq!((c.amount, c.target, c.deadline), (10, 300, DEADLINE));
    assert_eq!((c.total, c.balance), (0, 0));
    assert_eq!((c.notice, c.left, c.approved_payout), (NOTICE, 0, None));
}

#[test]
fn open_collection_checks_amounts_dates_and_title() {
    let s = Setup::new();
    let (group, officers) = s.save_group(3);
    let open = |title: &str, amount: i128, target: i128, deadline: u64| {
        s.client
            .try_open_collection(
                &officers.get_unchecked(0),
                &group,
                &s.text(title),
                &amount,
                &target,
                &deadline,
                &NOTICE,
            )
            .map(|_| ())
    };
    assert_eq!(open("t", 0, 10, DEADLINE), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", -1, 10, DEADLINE), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", 10, 9, DEADLINE), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", 10, 10, DEADLINE), Ok(()));
    assert_eq!(open("t", 10, 10, START), Err(Ok(Error::BadDeadline)));
    assert_eq!(open("t", 10, 10, START + 1), Ok(()));
    assert_eq!(open("t", 10, 10, START + MAX_DURATION), Ok(()));
    assert_eq!(
        open("t", 10, 10, START + MAX_DURATION + 1),
        Err(Ok(Error::BadDeadline))
    );
    assert_eq!(open(&TEXT_65[..64], 10, 10, DEADLINE), Ok(()));
    assert_eq!(open(TEXT_65, 10, 10, DEADLINE), Err(Ok(Error::TooLong)));
}

#[test]
fn the_notice_must_be_between_the_minimum_and_14_days() {
    let s = Setup::new();
    let (group, officers) = s.save_group(3);
    assert_eq!(s.client.get_min_notice(), MIN_NOTICE);
    let open = |notice: u64| {
        s.client
            .try_open_collection(
                &officers.get_unchecked(0),
                &group,
                &s.text("t"),
                &10,
                &10,
                &DEADLINE,
                &notice,
            )
            .map(|_| ())
    };
    assert_eq!(MAX_NOTICE, 14 * DAY_IN_SECONDS);
    for bad in [0, MIN_NOTICE - 1, MAX_NOTICE + 1, u64::MAX] {
        assert_eq!(open(bad), Err(Ok(Error::BadNotice)));
    }
    assert_eq!(open(MIN_NOTICE), Ok(()));
    assert_eq!(open(MAX_NOTICE), Ok(()));
}

#[test]
fn the_smallest_and_largest_minimum_notice_can_be_deployed() {
    let env = Env::default();
    for min_notice in [1, MAX_NOTICE] {
        let contract = env.register(Tallypot, (min_notice,));
        let client = TallypotClient::new(&env, &contract);
        assert_eq!(client.get_min_notice(), min_notice);
    }
}

#[test]
#[should_panic(expected = "#23")]
fn a_minimum_notice_of_zero_cannot_be_deployed() {
    Env::default().register(Tallypot, (0u64,));
}

#[test]
#[should_panic(expected = "#23")]
fn a_minimum_notice_over_14_days_cannot_be_deployed() {
    Env::default().register(Tallypot, (MAX_NOTICE + 1,));
}

#[test]
fn open_collection_is_for_officers_only() {
    let s = Setup::new();
    let (group, officers) = s.save_group(3);
    let member = s.save_member(group, FUNDS);
    let officer = officers.get_unchecked(0);
    let open = |who: &Address, group: u32| {
        s.client
            .try_open_collection(who, &group, &s.text("t"), &10, &10, &DEADLINE, &NOTICE)
    };
    assert_eq!(open(&officer, 99), Err(Ok(Error::GroupNotFound)));
    assert_eq!(open(&member, group), Err(Ok(Error::NotOfficer)));
    s.env.set_auths(&[]);
    assert!(matches!(open(&officer, group), Err(Err(_))));
}

#[test]
fn pay_moves_the_money_and_records_it() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 3);
    let payer = members.get_unchecked(1);
    let id = s.save_collection(group, 30, 0);
    s.set_time(START + 60);

    s.client.pay(&payer, &id);
    assert_eq!(s.env.auths()[0].0, payer);
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.client.address),
        [Paid {
            collection_id: id,
            member: payer.clone(),
            amount: AMOUNT,
            paid_at: START + 60,
        }
        .to_xdr(&s.env, &s.client.address)]
    );

    assert_eq!(s.balance(&payer), FUNDS - AMOUNT);
    assert_eq!(s.balance(&s.client.address), AMOUNT);
    let info = s.client.get_collection(&id);
    assert_eq!(info.status, Open);
    assert_eq!(
        (info.collection.total, info.collection.balance),
        (AMOUNT, AMOUNT)
    );
    let row = |index: u32, paid_at: Option<u64>| MemberPayment {
        member: members.get_unchecked(index),
        paid_at,
        refunded: false,
        chipped_back: None,
    };
    assert_eq!(
        s.client.get_payments(&id, &0, &20),
        Vec::from_array(
            &s.env,
            [row(0, None), row(1, Some(START + 60)), row(2, None)]
        )
    );
}

#[test]
fn pay_rejects_bad_calls() {
    let s = Setup::new();
    let (group, officers) = s.save_group(3);
    let (a, b) = (s.save_member(group, FUNDS), s.save_member(group, FUNDS));
    let id = s.save_collection(group, 30, 0);

    assert_eq!(
        s.client.try_pay(&a, &99),
        Err(Ok(Error::CollectionNotFound))
    );
    assert_eq!(
        s.client.try_pay(&s.user(FUNDS), &id),
        Err(Ok(Error::NotMember))
    );
    assert_eq!(
        s.client.try_pay(&officers.get_unchecked(0), &id),
        Err(Ok(Error::NotMember))
    );
    s.client.pay(&a, &id);
    assert_eq!(s.client.try_pay(&a, &id), Err(Ok(Error::AlreadyPaid)));
    s.env.set_auths(&[]);
    assert!(matches!(s.client.try_pay(&b, &id), Err(Err(_))));
    assert_eq!(s.balance(&s.client.address), AMOUNT);
}

#[test]
fn a_member_without_enough_money_is_not_recorded_as_paid() {
    let s = Setup::new();
    let (group, _) = s.save_group(3);
    let broke = s.save_member(group, 0);
    let id = s.save_collection(group, 10, 0);
    assert!(s.client.try_pay(&broke, &id).is_err());
    let info = s.client.get_collection(&id);
    assert_eq!((info.collection.total, info.status), (0, Open));
    let row = s.client.get_payments(&id, &0, &1).get_unchecked(0);
    assert_eq!(row.paid_at, None);
}

#[test]
fn a_payment_exactly_at_the_deadline_can_reach_the_target_exactly() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 2);
    let first = members.get_unchecked(0);
    let id = s.save_collection(group, 20, 0);
    s.client.pay(&first, &id);
    s.set_time(DEADLINE);
    assert_eq!(s.client.get_collection(&id).status, Open);

    s.client.pay(&members.get_unchecked(1), &id);
    assert_eq!(s.client.get_collection(&id).status, Funded);
    s.set_time(DEADLINE + 1);
    assert_eq!(s.client.get_collection(&id).status, Funded);
    assert_eq!(
        s.client.try_refund(&id, &first),
        Err(Ok(Error::NotRefundable))
    );
}

#[test]
fn late_payments_are_accepted_only_when_funded() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 1);
    let late = members.get_unchecked(0);
    let funded = s.save_collection(group, 10, 10);
    let failed = s.save_collection(group, 20, 10);
    s.set_time(DEADLINE + 1);

    s.client.pay(&late, &funded);
    assert_eq!(s.client.get_collection(&funded).collection.total, 20);
    assert_eq!(s.client.get_collection(&failed).status, Failed);
    assert_eq!(
        s.client.try_pay(&late, &failed),
        Err(Ok(Error::CollectionClosed))
    );
}

#[test]
fn a_failed_collection_refunds_each_payer_once_without_signatures() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 3);
    let payers = members.slice(0..2);
    let id = s.save_collection(group, 30, 0);
    for payer in payers.iter() {
        s.client.pay(&payer, &id);
    }
    s.set_time(DEADLINE + 1);
    s.env.set_auths(&[]);

    for (n, payer) in (1i128..).zip(payers) {
        s.client.refund(&id, &payer);
        assert_eq!(
            s.env.events().all().filter_by_contract(&s.client.address),
            [Refunded {
                collection_id: id,
                member: payer.clone(),
                amount: AMOUNT,
            }
            .to_xdr(&s.env, &s.client.address)]
        );
        assert_eq!(s.balance(&payer), FUNDS);
        let c = s.client.get_collection(&id).collection;
        assert_eq!((c.total, c.balance), (20, 20 - n * AMOUNT));
        assert_eq!(i128::from(c.left), n);
        assert_eq!(s.balance(&s.client.address), c.balance);
        assert_eq!(
            s.client.try_refund(&id, &payer),
            Err(Ok(Error::AlreadyRefunded))
        );
    }
    assert_eq!(s.client.get_collection(&id).status, Failed);
    assert_eq!(
        s.client.try_refund(&id, &members.get_unchecked(2)),
        Err(Ok(Error::NotPaid))
    );
    let rows = s.client.get_payments(&id, &0, &20);
    assert!(rows.get_unchecked(0).refunded);
    assert!(!rows.get_unchecked(2).refunded);
}

#[test]
fn refund_fails_before_the_deadline() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 1);
    let payer = members.get_unchecked(0);
    let id = s.save_collection(group, 20, 0);
    s.client.pay(&payer, &id);
    for time in [START, DEADLINE] {
        s.set_time(time);
        assert_eq!(
            s.client.try_refund(&id, &payer),
            Err(Ok(Error::NotRefundable))
        );
    }
    assert_eq!(
        s.client.try_refund(&99, &payer),
        Err(Ok(Error::CollectionNotFound))
    );
}

#[test]
fn refunding_one_collection_leaves_the_others_alone() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 1);
    let payer = members.get_unchecked(0);
    let failed = s.save_collection(group, 20, 0);
    let funded = s.save_collection(group, 10, 0);
    s.client.pay(&payer, &failed);
    s.client.pay(&payer, &funded);
    s.set_time(DEADLINE + 1);
    s.client.refund(&failed, &payer);
    assert_eq!(s.client.get_collection(&funded).collection.balance, AMOUNT);
    assert_eq!(s.balance(&s.client.address), AMOUNT);
}

#[test]
fn get_payments_rejects_bad_calls_and_a_full_page_fits() {
    let s = Setup::new();
    let (group, members) = group_with_members(&s, 20);
    let id = s.save_collection(group, 200, 0);
    for member in members {
        s.client.pay(&member, &id);
    }
    let rows = s.client.get_payments(&id, &0, &20);
    assert_eq!(rows.len(), 20);
    assert!(rows.iter().all(|row| row.paid_at == Some(START)));
    assert_eq!(
        s.client.try_get_payments(&id, &0, &21),
        Err(Ok(Error::TooMany))
    );
    assert_eq!(
        s.client.try_get_payments(&99, &0, &20),
        Err(Ok(Error::CollectionNotFound))
    );
    assert_eq!(
        s.client.try_get_collection(&99),
        Err(Ok(Error::CollectionNotFound))
    );
}
