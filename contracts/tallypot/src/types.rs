use soroban_sdk::{contracttype, Address, String, Vec};

pub const MIN_OFFICERS: u32 = 3;
pub const MAX_OFFICERS: u32 = 5;
pub const MAX_MEMBERS_PER_CALL: u32 = 20;
pub const MAX_PAGE: u32 = 20;
/// Longest group name, collection title or payout note, in bytes.
pub const MAX_TEXT: u32 = 64;

pub const DAY_IN_SECONDS: u64 = 86_400;
/// Longest time a collection can stay open.
pub const MAX_DURATION: u64 = 90 * DAY_IN_SECONDS;
/// How long a payout or officer-change request can be approved, and how long an
/// approved payout can be paid once its wait is over.
pub const REQUEST_TTL: u64 = 14 * DAY_IN_SECONDS;

/// Longest wait between approving a payout and paying it. The shortest is set
/// once per deployment.
pub const MAX_NOTICE: u64 = 14 * DAY_IN_SECONDS;

/// Ledgers close about every 5 seconds.
pub const DAY_IN_LEDGERS: u32 = 17_280;
pub const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
pub const TTL_EXTEND_TO: u32 = 120 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    NextGroupId,
    NextCollectionId,
    NextPayoutId,
    MinNotice,
    Group(u32),
    /// (group, address): set when the address is a member.
    Member(u32, Address),
    /// (group, index): the member at that position, for paging.
    MemberAt(u32, u32),
    Collection(u32),
    /// (collection, member)
    Payment(u32, Address),
    Payout(u32),
    /// (group, proposer): each officer has their own slot.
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
    /// What each member pays.
    pub amount: i128,
    pub target: i128,
    pub deadline: u64,
    /// Seconds an approved payout must wait before it can be paid.
    pub notice: u64,
    /// Everything ever paid in. Never goes down.
    pub total: i128,
    /// What the contract still holds for this collection.
    pub balance: i128,
    /// How many payers got their share back, by chipping back or by a refund.
    pub left: u32,
    /// The last approved payout, until it is paid, failed or cancelled. It may have
    /// expired; `storage::has_live_payout` checks that.
    pub approved_payout: Option<u32>,
}

/// Worked out by `storage::status`, never stored.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollectionStatus {
    /// Locked: no spending and no refunds.
    Open,
    /// Can be spent, not refunded.
    Funded,
    /// Missed its target. Can be refunded, never spent.
    Failed,
    /// Reached its target, but the payers still in no longer add up to it. What is
    /// left can be refunded, never spent.
    Closed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payment {
    pub paid_at: u64,
    pub refunded: bool,
    pub chipped_back: Option<i128>,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PayoutStatus {
    Pending,
    /// Waiting to be paid. Members can chip back until it is.
    Approved,
    Executed,
    Cancelled,
    /// Could not be paid when its wait was over.
    Failed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Payout {
    pub collection_id: u32,
    pub payee: Address,
    pub amount: i128,
    pub note: String,
    pub requested_by: Address,
    pub approved_by: Option<Address>,
    /// When it can be paid. Empty until it is approved.
    pub payable_at: Option<u64>,
    /// Last second to approve it or, once approved, to pay it.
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

/// Returned by `get_collection`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionInfo {
    pub collection: Collection,
    pub status: CollectionStatus,
}

/// One row of `get_payments`. `paid_at` is empty if the member has not paid.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberPayment {
    pub member: Address,
    pub paid_at: Option<u64>,
    /// The `Refunded` event has the amount, which can be less than was paid if the
    /// collection had closed after some of the money was spent.
    pub refunded: bool,
    /// What the member took back on leaving. Empty if they have not left.
    pub chipped_back: Option<i128>,
}
