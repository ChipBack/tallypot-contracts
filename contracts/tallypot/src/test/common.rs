use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::{Address, Env, String, Vec};

use crate::storage;
use crate::types::{Collection, DataKey, Group, Payment};
use crate::{Tallypot, TallypotClient};

pub const START: u64 = 1_800_000_000;
pub const DAY: u64 = 24 * 60 * 60;
pub const AMOUNT: i128 = 10;
pub const STARTING_FUNDS: i128 = 1_000;

pub struct Setup {
    pub env: Env,
    pub client: TallypotClient<'static>,
    pub token: TokenClient<'static>,
    pub officers: Vec<Address>,
}

impl Setup {
    /// All signatures are mocked. Call `reject_all_signatures` to test without them.
    pub fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_timestamp(START);
        let client = TallypotClient::new(&env, &env.register(Tallypot, ()));
        let asset = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token = TokenClient::new(&env, &asset.address());
        let officers = Vec::from_array(
            &env,
            core::array::from_fn::<_, 3, _>(|_| Address::generate(&env)),
        );
        Setup {
            env,
            client,
            token,
            officers,
        }
    }

    pub fn officer(&self, index: u32) -> Address {
        self.officers.get_unchecked(index)
    }

    pub fn text(&self, value: &str) -> String {
        String::from_str(&self.env, value)
    }

    pub fn funded_user(&self) -> Address {
        let user = Address::generate(&self.env);
        StellarAssetClient::new(&self.env, &self.token.address).mint(&user, &STARTING_FUNDS);
        user
    }

    pub fn funded_users(&self, count: u32) -> Vec<Address> {
        let mut users = Vec::new(&self.env);
        for _ in 0..count {
            users.push_back(self.funded_user());
        }
        users
    }

    pub fn reject_all_signatures(&self) {
        self.env.set_auths(&[]);
    }

    pub fn pass_time(&self, seconds: u64) {
        let now = self.env.ledger().timestamp();
        self.env.ledger().set_timestamp(now + seconds);
    }

    /// Writes a group straight to storage, without calling the contract.
    pub fn save_group(&self, members: &Vec<Address>) -> u32 {
        self.env.as_contract(&self.client.address, || {
            let group_id = storage::next_id(&self.env, &DataKey::NextGroupId);
            for (index, member) in members.iter().enumerate() {
                storage::save_member(&self.env, group_id, index as u32, &member);
            }
            storage::save_group(
                &self.env,
                group_id,
                &Group {
                    name: self.text("Class of 2016"),
                    token: self.token.address.clone(),
                    officers: self.officers.clone(),
                    member_count: members.len(),
                },
            );
            group_id
        })
    }

    /// Writes a collection of `AMOUNT` per member straight to storage, already
    /// paid by `payers`, and mints the matching tokens to the contract.
    /// The deadline is one day away.
    pub fn save_collection(&self, group_id: u32, target: i128, payers: &Vec<Address>) -> u32 {
        let total = AMOUNT * i128::from(payers.len());
        if total > 0 {
            StellarAssetClient::new(&self.env, &self.token.address)
                .mint(&self.client.address, &total);
        }
        self.env.as_contract(&self.client.address, || {
            let now = self.env.ledger().timestamp();
            let collection_id = storage::next_id(&self.env, &DataKey::NextCollectionId);
            for payer in payers.iter() {
                storage::save_payment(
                    &self.env,
                    collection_id,
                    &payer,
                    &Payment {
                        paid_at: now,
                        refunded: false,
                    },
                );
            }
            storage::save_collection(
                &self.env,
                collection_id,
                &Collection {
                    group_id,
                    title: self.text("Hall hire"),
                    amount: AMOUNT,
                    target,
                    deadline: now + DAY,
                    total,
                    balance: total,
                },
            );
            collection_id
        })
    }
}
