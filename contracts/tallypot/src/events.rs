use soroban_sdk::{contractevent, Address, String, Vec};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupCreated {
    #[topic]
    pub group_id: u32,
    pub creator: Address,
    pub token: Address,
    pub officers: Vec<Address>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberAdded {
    #[topic]
    pub group_id: u32,
    pub member: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionOpened {
    #[topic]
    pub group_id: u32,
    #[topic]
    pub collection_id: u32,
    pub title: String,
    pub amount: i128,
    pub target: i128,
    pub deadline: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paid {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub member: Address,
    pub amount: i128,
    pub paid_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refunded {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayoutRequested {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
    pub officer: Address,
    pub payee: Address,
    pub amount: i128,
    pub note: String,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayoutExecuted {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
    pub officer: Address,
    pub payee: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayoutCancelled {
    #[topic]
    pub collection_id: u32,
    #[topic]
    pub payout_id: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfficerChangeProposed {
    #[topic]
    pub group_id: u32,
    pub proposer: Address,
    pub old: Address,
    pub new: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfficerChanged {
    #[topic]
    pub group_id: u32,
    pub old: Address,
    pub new: Address,
}
