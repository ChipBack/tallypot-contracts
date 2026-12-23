use soroban_sdk::contracterror;

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    GroupNotFound = 1,
    CollectionNotFound = 2,
    PayoutNotFound = 3,
    ProposalNotFound = 4,
    NotOfficer = 5,
    NotMember = 6,
    BadOfficerList = 7,
    BadAmount = 8,
    BadDeadline = 9,
    TooLong = 10,
    TooMany = 11,
    AlreadyPaid = 12,
    CollectionClosed = 13,
    NotRefundable = 14,
    NotPaid = 15,
    AlreadyRefunded = 16,
    NotFunded = 17,
    InsufficientBalance = 18,
    BadPayee = 19,
    PayoutNotPending = 20,
    RequestExpired = 21,
    ApproverNotAllowed = 22,
}
