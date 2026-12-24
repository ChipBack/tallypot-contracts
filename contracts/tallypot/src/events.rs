use soroban_sdk::{contractevent, Address, String, Vec};

#[contractevent]
pub struct GroupCreated {
    #[topic]
    pub group_id: u32,
    pub creator: Address,
    pub token: Address,
    pub officers: Vec<Address>,
}

#[contractevent]
pub struct MemberAdded {
    #[topic]
    pub group_id: u32,
    #[topic]
    pub member: Address,
}

#[contractevent]
pub struct CollectionOpened {
    #[topic]
    pub group_id: u32,
    #[topic]
    pub collection_id: u32,
    pub title: String,
    pub amount: i128,
    pub target: i128,
    pub deadline: u64,
    pub notice: u64,
}

#[contractevent]
pub struct Paid {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub member: Address,
    pub amount: i128,
    pub paid_at: u64,
}

#[contractevent]
pub struct Refunded {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
pub struct ChippedBack {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub member: Address,
    pub amount: i128,
}

/// Too many payers left. `balance` is what the others can now be refunded.
#[contractevent]
pub struct CollectionClosed {
    #[topic]
    pub collection_id: u32,
    pub balance: i128,
}

#[contractevent]
pub struct PayoutRequested {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
    pub requested_by: Address,
    pub payee: Address,
    pub amount: i128,
    pub note: String,
    pub expires_at: u64,
}

#[contractevent]
pub struct PayoutApproved {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
    pub approved_by: Address,
    pub payable_at: u64,
    pub expires_at: u64,
}

#[contractevent]
pub struct PayoutExecuted {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
    pub approved_by: Address,
    pub payee: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PayoutFailed {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
}

#[contractevent]
pub struct PayoutCancelled {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
}

#[contractevent]
pub struct OfficerChangeProposed {
    #[topic]
    pub group_id: u32,
    #[topic]
    pub proposer: Address,
    pub old: Address,
    pub new: Address,
}

#[contractevent]
pub struct OfficerChanged {
    #[topic]
    pub group_id: u32,
    pub old: Address,
    pub new: Address,
}
