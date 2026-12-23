//! Shared test setup. `Setup::new` approves every signature; call
//! `env.set_auths(&[])` before a call that must fail without one.
#![allow(dead_code)]

use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::{Address, Env, String, Vec};

use crate::types::{Collection, Group, DAY_IN_SECONDS};
use crate::{storage, Tallypot, TallypotClient};

pub const START: u64 = 1_800_000_000;
/// The shortest wait the test contract allows.
pub const MIN_NOTICE: u64 = 60;
/// The wait on collections made by `Setup::save_collection`.
pub const NOTICE: u64 = DAY_IN_SECONDS;

pub struct Setup {
    pub env: Env,
    pub client: TallypotClient<'static>,
    pub token: Address,
}

impl Setup {
    pub fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(START);
        let contract = env.register(Tallypot, (MIN_NOTICE,));
        let client = TallypotClient::new(&env, &contract);
        let token = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        Self { env, client, token }
    }

    pub fn text(&self, value: &str) -> String {
        String::from_str(&self.env, value)
    }

    pub fn set_time(&self, timestamp: u64) {
        self.env.ledger().set_timestamp(timestamp);
    }

    /// A new address holding `amount` of the group token.
    pub fn user(&self, amount: i128) -> Address {
        let user = Address::generate(&self.env);
        self.mint(&user, amount);
        user
    }

    pub fn mint(&self, to: &Address, amount: i128) {
        if amount > 0 {
            StellarAssetClient::new(&self.env, &self.token).mint(to, &amount);
        }
    }

    pub fn balance(&self, of: &Address) -> i128 {
        TokenClient::new(&self.env, &self.token).balance(of)
    }

    /// Runs `f` as the contract, for reading or writing its storage directly.
    pub fn in_contract<T>(&self, f: impl FnOnce() -> T) -> T {
        self.env.as_contract(&self.client.address, f)
    }

    /// Saves a group straight to storage, without `create_group`.
    pub fn save_group(&self, officer_count: u32) -> (u32, Vec<Address>) {
        let mut officers = Vec::new(&self.env);
        for _ in 0..officer_count {
            officers.push_back(Address::generate(&self.env));
        }
        let group = Group {
            name: self.text("Class of 2016"),
            token: self.token.clone(),
            officers: officers.clone(),
            member_count: 0,
        };
        let id = self.in_contract(|| {
            let id = storage::take_group_id(&self.env);
            storage::save_group(&self.env, id, &group);
            id
        });
        (id, officers)
    }

    /// Adds a member holding `amount`, without `add_members`.
    pub fn save_member(&self, group_id: u32, amount: i128) -> Address {
        let member = self.user(amount);
        self.in_contract(|| {
            let mut group = storage::load_group(&self.env, group_id).unwrap();
            storage::save_member(&self.env, group_id, group.member_count, &member);
            group.member_count += 1;
            storage::save_group(&self.env, group_id, &group);
        });
        member
    }

    /// Saves a collection of 10 per member, due in 7 days, without
    /// `open_collection`. `paid` is already in it, and the contract holds the
    /// tokens. It is funded when `paid >= target`.
    pub fn save_collection(&self, group_id: u32, target: i128, paid: i128) -> u32 {
        self.mint(&self.client.address, paid);
        let collection = Collection {
            group_id,
            title: self.text("Reunion hall"),
            amount: 10,
            target,
            deadline: START + 7 * DAY_IN_SECONDS,
            notice: NOTICE,
            total: paid,
            balance: paid,
            left: 0,
            approved_payout: None,
        };
        self.in_contract(|| {
            let id = storage::take_collection_id(&self.env);
            storage::save_collection(&self.env, id, &collection);
            id
        })
    }
}
