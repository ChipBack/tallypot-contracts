use soroban_sdk::{contracttype, Address, String, Vec};

pub const MIN_OFFICERS: u32 = 3;
pub const MAX_OFFICERS: u32 = 5;
pub const MAX_MEMBERS_PER_CALL: u32 = 20;
pub const MAX_PAGE: u32 = 20;
/// In bytes, not characters.
pub const MAX_TEXT: u32 = 64;

const DAY_IN_SECONDS: u64 = 24 * 60 * 60;
pub const MAX_DURATION: u64 = 90 * DAY_IN_SECONDS;
pub const REQUEST_TTL: u64 = 14 * DAY_IN_SECONDS;

/// Assumes one ledger every 5 seconds.
const DAY_IN_LEDGERS: u32 = 17_280;
pub const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
pub const TTL_EXTEND_TO: u32 = 120 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    NextGroupId,
    NextCollectionId,
    NextPayoutId,
    Group(u32),
    Member(u32, Address),
    MemberAt(u32, u32),
    Collection(u32),
    Payment(u32, Address),
    Payout(u32),
    OfficerChange(u32, Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub name: String,
    pub token: Address,
    pub officers: Vec<Address>,
    pub member_count: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Collection {
    pub group_id: u32,
    pub title: String,
    pub amount: i128,
    pub target: i128,
    pub deadline: u64,
    /// Everything ever paid in. Never decreases.
    pub total: i128,
    /// What is left after refunds and payouts.
    pub balance: i128,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollectionStatus {
    Open,
    Funded,
    Failed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionView {
    pub collection: Collection,
    pub status: CollectionStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payment {
    pub paid_at: u64,
    pub refunded: bool,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PayoutStatus {
    Pending,
    Executed,
    Cancelled,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payout {
    pub collection_id: u32,
    pub payee: Address,
    pub amount: i128,
    pub note: String,
    pub requested_by: Address,
    pub expires_at: u64,
    pub status: PayoutStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfficerChange {
    pub old: Address,
    pub new: Address,
    pub expires_at: u64,
}
