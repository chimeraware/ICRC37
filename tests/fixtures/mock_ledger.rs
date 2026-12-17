//! Test double for local payment tests. This module holds no balances.
use candid::{CandidType, Deserialize, Nat, Principal};
use ic_cdk_macros::update;

#[derive(CandidType, Deserialize)]
struct Account {
    owner: Principal,
}

#[derive(CandidType, Deserialize)]
struct AllowanceRequest {
    account: Account,
    spender: Account,
}

#[derive(CandidType)]
struct Allowance {
    allowance: Nat,
    expires_at: Option<u64>,
}

#[update]
fn icrc2_allowance(args: AllowanceRequest) -> Allowance {
    assert_eq!(args.spender.owner, ic_cdk::caller());
    let allowed = args.account.owner == Principal::self_authenticating(&[2u8; 32]);
    Allowance {
        allowance: Nat::from(if allowed { 500u64 } else { 0 }),
        expires_at: None,
    }
}

#[derive(CandidType, Deserialize)]
struct Payment {
    from: Account,
    to: Account,
    amount: Nat,
    fee: Option<Nat>,
}

#[derive(CandidType)]
enum Error {
    TemporarilyUnavailable,
}

#[update]
fn icrc2_transfer_from(args: Payment) -> Result<Nat, Error> {
    assert_eq!(args.from.owner, Principal::self_authenticating(&[2u8; 32]));
    assert_eq!(args.to.owner, ic_cdk::caller());
    assert_eq!(args.fee, Some(Nat::from(5u64)));
    if args.amount == Nat::from(100u64) {
        Ok(Nat::from(42u64))
    } else {
        Err(Error::TemporarilyUnavailable)
    }
}
