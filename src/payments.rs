use super::*;

use num_traits::ToPrimitive;
// ICRC-2 types for token transfers
#[derive(CandidType, Deserialize, Clone, Debug)]
struct TokenAccount {
    owner: Principal,
    subaccount: Option<Vec<u8>>,
}

// ICRC-1 transfer types for refunds
#[derive(CandidType, Deserialize, Clone, Debug)]
struct TokenTransferArgs {
    from_subaccount: Option<Vec<u8>>,
    to: TokenAccount,
    amount: Nat,
    fee: Option<Nat>,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
enum TokenTransferResult {
    Ok(Nat),
    Err(TokenTransferError),
}

#[derive(CandidType, Deserialize, Clone, Debug)]
enum TokenTransferError {
    BadFee { expected_fee: Nat },
    BadBurn { min_burn_amount: Nat },
    InsufficientFunds { balance: Nat },
    TooOld,
    CreatedInFuture { ledger_time: u64 },
    Duplicate { duplicate_of: Nat },
    TemporarilyUnavailable,
    GenericError { error_code: Nat, message: String },
}

#[derive(CandidType, Deserialize, Clone, Debug)]
struct TokenAllowanceArgs {
    account: TokenAccount,
    spender: TokenAccount,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
struct TokenAllowanceResult {
    allowance: Nat,
    expires_at: Option<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
struct TokenTransferFromArgs {
    spender_subaccount: Option<Vec<u8>>,
    from: TokenAccount,
    to: TokenAccount,
    amount: Nat,
    fee: Option<Nat>,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

#[derive(CandidType, Deserialize, Clone, Debug)]
enum TokenTransferFromResult {
    Ok(Nat),
    Err(TokenTransferFromError),
}

#[derive(CandidType, Deserialize, Clone, Debug)]
enum TokenTransferFromError {
    BadFee { expected_fee: Nat },
    BadBurn { min_burn_amount: Nat },
    InsufficientFunds { balance: Nat },
    InsufficientAllowance { allowance: Nat },
    TooOld,
    CreatedInFuture { ledger_time: u64 },
    Duplicate { duplicate_of: Nat },
    TemporarilyUnavailable,
    GenericError { error_code: Nat, message: String },
}

pub(super) fn get_default_token_canister() -> Principal {
    // ICP ledger mainnet canister ID
    Principal::from_text("ryjl3-tyaaa-aaaaa-aaaba-cai").unwrap()
}

// A successful result is the ledger block height, distinct from a local transaction ID.
pub(super) async fn collect_payment(
    buyer: Principal,
    ledger: Principal,
    amount: Nat,
    fee: Nat,
) -> Result<Nat, String> {
    let from = TokenAccount {
        owner: buyer,
        subaccount: None,
    };
    let to = TokenAccount {
        owner: ic_cdk::id(),
        subaccount: None,
    };
    let request = TokenAllowanceArgs {
        account: from.clone(),
        spender: to.clone(),
    };
    let (allowance,): (TokenAllowanceResult,) = ic_cdk::call(ledger, "icrc2_allowance", (request,))
        .await
        .map_err(|e| format!("Allowance check failed: {e:?}"))?;
    let required = amount.clone() + fee.clone();
    if allowance.allowance < required || allowance.expires_at.is_some_and(|at| at <= time()) {
        return Err(format!(
            "Insufficient allowance. Approve {required} base units for {} on {ledger}",
            to.owner
        ));
    }
    let transfer = TokenTransferFromArgs {
        spender_subaccount: None,
        from,
        to,
        amount,
        fee: Some(fee),
        memo: Some(vec![0]),
        created_at_time: Some(time()),
    };
    let (result,): (TokenTransferFromResult,) =
        ic_cdk::call(ledger, "icrc2_transfer_from", (transfer,))
            .await
            .map_err(|e| format!("Ledger call failed: {e:?}"))?;
    match result {
        TokenTransferFromResult::Ok(block) => Ok(block),
        TokenTransferFromResult::Err(e) => Err(format!("Token transfer failed: {e:?}")),
    }
}

// Refund function for failed payments
#[cfg_attr(test, candid::candid_method(update))]
#[update]
async fn admin_refund_payment(
    user_principal: Principal,
    token_canister_id: Principal,
    original_amount: Nat,
    token_fee: Option<Nat>,
    memo: Option<Vec<u8>>,
) -> Result<u64, String> {
    if !is_system_admin(caller()) {
        return Err("Only system admins can refund payments".into());
    }
    // Use provided fee or default for the refund transaction
    let refund_fee = token_fee.unwrap_or_else(|| Nat::from(10_000u64)); // 0.0001 ICP default fee

    // Perform the transfer back to the user
    // Note: We refund the original amount, and the fee for this refund transaction
    // will be deducted from the canister's balance
    let transfer_args = TokenTransferArgs {
        from_subaccount: None,
        to: TokenAccount {
            owner: user_principal,
            subaccount: None,
        },
        amount: original_amount.clone(),
        fee: Some(refund_fee.clone()),
        memo: memo.or_else(|| Some(vec![1])), // Different memo for refunds
        created_at_time: Some(ic_cdk::api::time()),
    };

    let transfer_result: Result<(TokenTransferResult,), _> =
        ic_cdk::call(token_canister_id, "icrc1_transfer", (transfer_args,)).await;

    match transfer_result {
        Ok((TokenTransferResult::Ok(block_height),)) => {
            // Convert Nat to u64 for transaction ID
            let block = block_height
                .0
                .to_u64()
                .ok_or("Refund sent but block height exceeds nat64")?;
            record_transaction(
                "refund",
                0,
                ic_cdk::id(),
                user_principal,
                Some(original_amount),
                Some(refund_fee),
                None,
                format!("refund via_token:{token_canister_id} ledger_tx:{block}"),
            );
            Ok(block)
        }
        Ok((TokenTransferResult::Err(e),)) => Err(format!("Token refund failed: {:?}", e)),
        Err(e) => Err(format!("Inter-canister call to transfer failed: {:?}", e)),
    }
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
async fn admin_transfer_icp_to_royalty_recipient(
    amount: Nat,
    token_fee: Option<Nat>,
    memo: Option<Vec<u8>>,
) -> Result<u64, String> {
    let caller = caller();

    if !is_system_admin(caller) {
        return Err(
            "Unauthorized: Only system admins can transfer ICP to royalty recipient".to_string(),
        );
    }

    let royalty_recipient =
        COLLECTION_DETAILS.with(|details| details.borrow().royalty_recipient.clone());

    let royalty_recipient = match royalty_recipient {
        Some(recipient) => recipient,
        None => return Err("Royalty recipient not configured in collection details".to_string()),
    };

    let royalty_basis_points =
        COLLECTION_DETAILS.with(|details| details.borrow().royalties.clone());

    let token_canister_id = get_default_token_canister();

    let transfer_fee = token_fee.unwrap_or_else(|| Nat::from(10_000u64));

    // Construct transfer arguments
    let transfer_args = TokenTransferArgs {
        from_subaccount: None,
        to: TokenAccount {
            owner: royalty_recipient,
            subaccount: None,
        },
        amount: amount.clone(),
        fee: Some(transfer_fee.clone()),
        memo: memo.clone().or_else(|| Some(vec![1])),
        created_at_time: Some(ic_cdk::api::time()),
    };

    // Perform the inter-canister call to transfer ICP
    let transfer_result: Result<(TokenTransferResult,), _> =
        ic_cdk::call(token_canister_id, "icrc1_transfer", (transfer_args,)).await;

    match transfer_result {
        Ok((TokenTransferResult::Ok(block_height),)) => {
            let block_height_u64 = block_height
                .0
                .to_u64()
                .ok_or("Payout sent but block height exceeds nat64")?;

            // Record the transaction in the log
            record_transaction(
                "royalty_transfer",
                0,                 // No specific token ID for royalty transfers
                ic_cdk::api::id(), // From the canister itself
                royalty_recipient, // To the royalty recipient
                Some(amount.clone()),
                Some(transfer_fee.clone()),
                memo,
                format!(
                    "admin_royalty_transfer: {} e8s ({}% royalty)",
                    amount,
                    royalty_basis_points.map_or(String::from("unspecified"), |bp| format!(
                        "{:.2}",
                        bp as f64 / 100.0
                    ))
                ),
            );

            Ok(block_height_u64)
        }
        Ok((TokenTransferResult::Err(e),)) => Err(format!("ICP royalty transfer failed: {:?}", e)),
        Err(e) => Err(format!(
            "Inter-canister call to transfer ICP failed: {:?}",
            e
        )),
    }
}
