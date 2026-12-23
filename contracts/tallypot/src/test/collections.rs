use soroban_sdk::testutils::{Address as _, Events as _};
use soroban_sdk::{Address, Event as _, Vec};

use super::common::{Setup, AMOUNT, DAY, START, STARTING_FUNDS};
use crate::errors::Error;
use crate::events::{CollectionOpened, Paid, Refunded};
use crate::types::CollectionStatus::{Failed, Funded, Open};
use crate::types::MAX_DURATION;

#[test]
fn open_collection_saves_it_and_emits_an_event() {
    let s = Setup::new();
    let group = s.save_group(&Vec::new(&s.env));
    let deadline = START + DAY;
    let id = s
        .client
        .open_collection(&s.officer(2), &group, &s.text("Hall"), &10, &300, &deadline);
    assert_eq!(s.env.auths()[0].0, s.officer(2));
    assert_eq!(
        s.env.events().all(),
        [CollectionOpened {
            group_id: group,
            collection_id: id,
            title: s.text("Hall"),
            amount: 10,
            target: 300,
            deadline,
        }
        .to_xdr(&s.env, &s.client.address)]
    );

    let view = s.client.get_collection(&id);
    assert_eq!(view.status, Open);
    let c = view.collection;
    assert_eq!((c.group_id, c.title), (group, s.text("Hall")));
    assert_eq!((c.amount, c.target, c.deadline), (10, 300, deadline));
    assert_eq!((c.total, c.balance), (0, 0));
}

#[test]
fn open_collection_checks_amounts_dates_and_title() {
    let s = Setup::new();
    let group = s.save_group(&Vec::new(&s.env));
    let open = |title: &str, amount: i128, target: i128, deadline: u64| {
        s.client
            .try_open_collection(
                &s.officer(0),
                &group,
                &s.text(title),
                &amount,
                &target,
                &deadline,
            )
            .map(|_| ())
    };
    let ok = START + DAY;
    assert_eq!(open("t", 0, 10, ok), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", -1, 10, ok), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", 10, 9, ok), Err(Ok(Error::BadAmount)));
    assert_eq!(open("t", 10, 10, ok), Ok(()));
    assert_eq!(open("t", 10, 10, START), Err(Ok(Error::BadDeadline)));
    assert_eq!(open("t", 10, 10, START + 1), Ok(()));
    assert_eq!(open("t", 10, 10, START + MAX_DURATION), Ok(()));
    assert_eq!(
        open("t", 10, 10, START + MAX_DURATION + 1),
        Err(Ok(Error::BadDeadline))
    );
    assert_eq!(open(&"a".repeat(64), 10, 10, ok), Ok(()));
    assert_eq!(open(&"a".repeat(65), 10, 10, ok), Err(Ok(Error::TooLong)));
}

#[test]
fn open_collection_is_for_officers_only() {
    let s = Setup::new();
    let member = s.funded_user();
    let group = s.save_group(&Vec::from_array(&s.env, [member.clone()]));
    let open = |who: &Address, group: u32| {
        s.client
            .try_open_collection(who, &group, &s.text("t"), &10, &10, &(START + DAY))
    };
    assert_eq!(open(&s.officer(0), 99), Err(Ok(Error::GroupNotFound)));
    assert_eq!(open(&member, group), Err(Ok(Error::NotOfficer)));
    s.reject_all_signatures();
    assert!(matches!(open(&s.officer(0), group), Err(Err(_))));
}

#[test]
fn pay_moves_the_money_and_records_it() {
    let s = Setup::new();
    let members = s.funded_users(3);
    let payer = members.get_unchecked(1);
    let group = s.save_group(&members);
    let id = s.save_collection(group, 30, &Vec::new(&s.env));
    s.pass_time(60);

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

    assert_eq!(s.token.balance(&payer), STARTING_FUNDS - AMOUNT);
    assert_eq!(s.token.balance(&s.client.address), AMOUNT);
    let view = s.client.get_collection(&id);
    assert_eq!(view.status, Open);
    assert_eq!(
        (view.collection.total, view.collection.balance),
        (AMOUNT, AMOUNT)
    );
    assert_eq!(
        s.client.get_payments(&id, &0, &20),
        Vec::from_array(
            &s.env,
            [
                (members.get_unchecked(0), None, false),
                (payer, Some(START + 60), false),
                (members.get_unchecked(2), None, false),
            ]
        )
    );
}

#[test]
fn pay_rejects_bad_calls() {
    let s = Setup::new();
    let members = s.funded_users(2);
    let (a, b) = (members.get_unchecked(0), members.get_unchecked(1));
    let group = s.save_group(&members);
    let id = s.save_collection(group, 30, &Vec::new(&s.env));

    assert_eq!(
        s.client.try_pay(&a, &99),
        Err(Ok(Error::CollectionNotFound))
    );
    assert_eq!(
        s.client.try_pay(&s.funded_user(), &id),
        Err(Ok(Error::NotMember))
    );
    assert_eq!(
        s.client.try_pay(&s.officer(0), &id),
        Err(Ok(Error::NotMember))
    );
    s.client.pay(&a, &id);
    assert_eq!(s.client.try_pay(&a, &id), Err(Ok(Error::AlreadyPaid)));
    s.reject_all_signatures();
    assert!(matches!(s.client.try_pay(&b, &id), Err(Err(_))));
    assert_eq!(s.token.balance(&s.client.address), AMOUNT);
}

#[test]
fn a_member_without_enough_money_is_not_recorded_as_paid() {
    let s = Setup::new();
    let broke = Address::generate(&s.env);
    let group = s.save_group(&Vec::from_array(&s.env, [broke.clone()]));
    let id = s.save_collection(group, 10, &Vec::new(&s.env));
    assert!(s.client.try_pay(&broke, &id).is_err());
    let view = s.client.get_collection(&id);
    assert_eq!((view.collection.total, view.status), (0, Open));
    assert_eq!(s.client.get_payments(&id, &0, &1).get_unchecked(0).1, None);
}

#[test]
fn a_payment_exactly_at_the_deadline_can_reach_the_target_exactly() {
    let s = Setup::new();
    let members = s.funded_users(2);
    let group = s.save_group(&members);
    let id = s.save_collection(group, 20, &members.slice(0..1));
    s.pass_time(DAY);
    assert_eq!(s.client.get_collection(&id).status, Open);

    s.client.pay(&members.get_unchecked(1), &id);
    assert_eq!(s.client.get_collection(&id).status, Funded);
    s.pass_time(1);
    assert_eq!(s.client.get_collection(&id).status, Funded);
    assert_eq!(
        s.client.try_refund(&id, &members.get_unchecked(0)),
        Err(Ok(Error::NotRefundable))
    );
}

#[test]
fn late_payments_are_accepted_only_when_funded() {
    let s = Setup::new();
    let members = s.funded_users(2);
    let late = members.get_unchecked(1);
    let group = s.save_group(&members);
    let funded = s.save_collection(group, 10, &members.slice(0..1));
    let failed = s.save_collection(group, 20, &members.slice(0..1));
    s.pass_time(DAY + 1);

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
    let members = s.funded_users(3);
    let group = s.save_group(&members);
    let id = s.save_collection(group, 30, &members.slice(0..2));
    s.pass_time(DAY + 1);
    s.reject_all_signatures();

    for (n, payer) in (1i128..).zip(members.slice(0..2)) {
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
        assert_eq!(s.token.balance(&payer), STARTING_FUNDS + AMOUNT);
        let c = s.client.get_collection(&id).collection;
        assert_eq!((c.total, c.balance), (20, 20 - n * AMOUNT));
        assert_eq!(s.token.balance(&s.client.address), c.balance);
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
    assert!(rows.get_unchecked(0).2);
    assert!(!rows.get_unchecked(2).2);
}

#[test]
fn refund_fails_before_the_deadline() {
    let s = Setup::new();
    let members = s.funded_users(1);
    let payer = members.get_unchecked(0);
    let group = s.save_group(&members);
    let id = s.save_collection(group, 20, &members);
    assert_eq!(
        s.client.try_refund(&id, &payer),
        Err(Ok(Error::NotRefundable))
    );
    s.pass_time(DAY);
    assert_eq!(
        s.client.try_refund(&id, &payer),
        Err(Ok(Error::NotRefundable))
    );
    assert_eq!(
        s.client.try_refund(&99, &payer),
        Err(Ok(Error::CollectionNotFound))
    );
}

#[test]
fn refunding_one_collection_leaves_the_others_alone() {
    let s = Setup::new();
    let members = s.funded_users(1);
    let payer = members.get_unchecked(0);
    let group = s.save_group(&members);
    let failed = s.save_collection(group, 20, &members);
    let funded = s.save_collection(group, 10, &members);
    s.pass_time(DAY + 1);
    s.client.refund(&failed, &payer);
    assert_eq!(s.client.get_collection(&funded).collection.balance, AMOUNT);
    assert_eq!(s.token.balance(&s.client.address), AMOUNT);
}

#[test]
fn get_payments_rejects_bad_calls_and_a_full_page_fits() {
    let s = Setup::new();
    let members = s.funded_users(20);
    let group = s.save_group(&members);
    let id = s.save_collection(group, 200, &members);
    assert_eq!(s.client.get_payments(&id, &0, &20).len(), 20);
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
