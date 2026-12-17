use super::*;

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_collection_metadata() -> Vec<(String, Value)> {
    let canister_id = ic_cdk::api::id();
    let total_minted = NFTS.with(|nfts| {
        nfts.borrow()
            .iter()
            .filter(|(_, nft)| nft.owner.owner != canister_id)
            .count() as u64
    });

    let mut metadata = COLLECTION_DETAILS.with(|details| {
        let details = details.borrow();
        let mut metadata = vec![
            // Required Fields
            ("icrc7:name".to_string(), Value::Text(details.name.clone())),
            (
                "icrc7:symbol".to_string(),
                Value::Text(details.symbol.clone()),
            ),
            (
                "icrc7:description".to_string(),
                Value::Text(details.description.clone()),
            ),
            // Optional Standard Fields
            (
                "icrc7:total_supply".to_string(),
                Value::Nat(Nat::from(details.supply_cap.unwrap_or(0))),
            ),
            (
                "icrc7:total_minted".to_string(),
                Value::Nat(Nat::from(total_minted)),
            ),
            (
                "icrc7:external_url".to_string(),
                Value::Text(details.external_url.clone()),
            ),
            // Implementation-specific parameters (correctly prefixed)
            (
                "icrc7:max_query_batch_size".to_string(),
                Value::Nat(Nat::from(MAX_QUERY_BATCH_SIZE)),
            ),
            (
                "icrc7:max_update_batch_size".to_string(),
                Value::Nat(Nat::from(MAX_UPDATE_BATCH_SIZE)),
            ),
            (
                "icrc7:default_take_value".to_string(),
                Value::Nat(Nat::from(DEFAULT_TAKE_VALUE)),
            ),
            (
                "icrc7:max_take_value".to_string(),
                Value::Nat(Nat::from(MAX_TAKE_VALUE)),
            ),
        ];

        // Add supply_cap if set
        if let Some(supply_cap) = details.supply_cap {
            metadata.push((
                "icrc7:supply_cap".to_string(),
                Value::Nat(Nat::from(supply_cap)),
            ));
        }

        // Add extended metadata fields if available
        if let Some(image) = &details.image {
            metadata.push(("icrc7:image".to_string(), Value::Text(image.clone())));
        }

        // Add background color if available
        if let Some(bg_color) = &details.background_color {
            metadata.push((
                "icrc7:background_color".to_string(),
                Value::Text(bg_color.clone()),
            ));
        }

        // Add royalty information if available
        if let Some(royalties) = details.royalties {
            metadata.push((
                "icrc7:royalties".to_string(),
                Value::Nat(Nat::from(royalties)),
            ));
        }

        if let Some(recipient) = &details.royalty_recipient {
            metadata.push((
                "icrc7:royalty_recipient".to_string(),
                Value::Text(recipient.to_string()),
            ));
        }

        // Add extended metadata fields if available
        if let Some(banner) = &details.banner_image {
            metadata.push((
                "icrc7:banner_image".to_string(),
                Value::Text(banner.clone()),
            ));
        }

        if let Some(featured) = &details.featured_image {
            metadata.push((
                "icrc7:featured_image".to_string(),
                Value::Text(featured.clone()),
            ));
        }

        if let Some(collection_info) = &details.collection_info {
            metadata.push((
                "icrc7:collection".to_string(),
                Value::Text(collection_info.clone()),
            ));
        }

        metadata
    });

    // Add admin information as a custom field (not part of ICRC-7 standard)
    let admins = ADMINS.with(|admins| {
        admins
            .borrow()
            .iter()
            .filter(|(_, admin_type)| **admin_type == AdminType::System)
            .map(|(principal, _)| principal.to_string())
            .collect::<Vec<String>>()
            .join(", ")
    });

    metadata.push(("owner".to_string(), Value::Text(admins)));

    metadata
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_name() -> String {
    COLLECTION_DETAILS.with(|details| details.borrow().name.clone())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_symbol() -> String {
    COLLECTION_DETAILS.with(|details| details.borrow().symbol.clone())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_description() -> Option<String> {
    Some(COLLECTION_DETAILS.with(|details| details.borrow().description.clone()))
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_total_supply() -> u64 {
    NFTS.with(|nfts| nfts.borrow().len() as u64)
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_supported_standards() -> Vec<Standard> {
    vec![
        Standard {
            name: "ICRC-21".to_string(),
            url: "https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-21".to_string(),
        },
        Standard {
            name: "ICRC-3".to_string(),
            url: "https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-3".to_string(),
        },
        Standard {
            name: "ICRC-7".to_string(),
            url: "https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-7".to_string(),
        },
        Standard {
            name: "ICRC-37".to_string(),
            url: "https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-37".to_string(),
        },
    ]
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn icrc21_canister_call_consent_message(
    consent_msg_request: ConsentMessageRequest,
) -> Result<ConsentInfo, Icrc21Error> {
    let method = consent_msg_request.method.trim();
    if method.is_empty() {
        return Err(Icrc21Error::UnsupportedCanisterCall(ErrorInfo {
            description: "Method must be provided".to_string(),
        }));
    }

    let action = match method {
        "icrc37_approve_tokens" => "approve the marketplace to transfer selected NFT(s)",
        "icrc37_approve_collection" => "approve collection-wide NFT transfers for a spender",
        "icrc37_transfer_from" => "transfer NFT(s) using an approved spender authorization",
        "icrc7_transfer" => "transfer NFT(s) from your account",
        _ => "perform an NFT canister action",
    };

    let message = format!(
        "# Approve NFT action\n\nYou are authorizing this dApp to {}.\n\nMethod: `{}`\nCanister: `{}`",
        action,
        method,
        ic_cdk::api::id().to_text()
    );

    Ok(ConsentInfo {
        consent_message: ConsentMessage::GenericDisplayMessage(message),
        metadata: consent_msg_request.user_preferences.metadata,
    })
}

// Token query methods
#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_token_metadata(token_ids: Vec<u64>) -> Vec<Option<Vec<(String, Value)>>> {
    token_ids
        .into_iter()
        .map(|token_id| {
            NFTS.with(|nfts| {
                nfts.borrow().get(&token_id).cloned().map(|nft| {
                    vec![
                        ("name".to_string(), Value::Text(nft.metadata.name.clone())),
                        (
                            "description".to_string(),
                            Value::Text(nft.metadata.description.clone()),
                        ),
                        (
                            "image".to_string(),
                            Value::Text(nft.metadata.image_url.clone()),
                        ),
                    ]
                })
            })
        })
        .collect()
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_owner_of(token_ids: Vec<u64>) -> Vec<Option<Account>> {
    token_ids
        .into_iter()
        .map(|token_id| {
            NFTS.with(|nfts| {
                nfts.borrow().get(&token_id).cloned().map(|nft| {
                    // Just return the Account directly
                    nft.owner
                })
            })
        })
        .collect()
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_balance_of(accounts: Vec<Account>) -> Vec<u64> {
    accounts
        .into_iter()
        .map(|account| {
            OWNER_TOKENS.with(|owner_tokens| {
                owner_tokens
                    .borrow()
                    .get(&account.owner)
                    .map_or(0, |tokens| tokens.len() as u64)
            })
        })
        .collect()
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_tokens(prev: Option<u64>, take: Option<u64>) -> Vec<u64> {
    let take_amount = take.unwrap_or(DEFAULT_TAKE_VALUE).min(MAX_TAKE_VALUE) as usize;
    let start_index = prev.unwrap_or(0) as usize;

    NFTS.with(|nfts| {
        // Get all token IDs and sort them for consistent pagination
        let mut all_tokens: Vec<u64> = nfts.borrow().iter().map(|(id, _)| *id).collect();
        all_tokens.sort();

        // Apply pagination using index-based approach
        all_tokens
            .into_iter()
            .skip(start_index)
            .take(take_amount)
            .collect()
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc7_tokens_of(account: Account, prev: Option<u64>, take: Option<u64>) -> Vec<u64> {
    let take_amount = take.unwrap_or(DEFAULT_TAKE_VALUE).min(MAX_TAKE_VALUE) as usize;
    let start_index = prev.unwrap_or(0) as usize;

    OWNER_TOKENS.with(|owner_tokens| {
        let tokens = owner_tokens
            .borrow()
            .get(&account.owner)
            .cloned()
            .unwrap_or_default();

        // Sort tokens to ensure consistent pagination
        let mut sorted_tokens: Vec<u64> = tokens.into_iter().collect();
        sorted_tokens.sort();

        // Apply pagination using index-based approach
        sorted_tokens
            .into_iter()
            .skip(start_index)
            .take(take_amount)
            .collect()
    })
}

// Transfer method
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn icrc7_transfer(args: Vec<TransferArg>) -> Vec<Option<TransferResult>> {
    args.into_iter()
        .map(|arg| {
            let caller = caller();
            let token_id = arg.token_id;

            // Check if token exists
            let owner = match NFTS.with(|nfts| nfts.borrow().get(&token_id).map(|n| n.owner.owner))
            {
                Some(owner) => owner,
                None => return Some(TransferResult::Err(TransferError::NotFound)),
            };

            if owner != caller || caller == Principal::anonymous() || mint::reserved(token_id) {
                return Some(TransferResult::Err(TransferError::Unauthorized));
            }

            let recipient = arg.to.owner;
            change_owner(
                token_id,
                caller,
                arg.to,
                arg.created_at_time.unwrap_or_else(time),
            );
            let transaction_id = record_transaction(
                "transfer",
                token_id,
                caller,
                recipient,
                None,
                None,
                arg.memo,
                "standard_transfer".to_string(),
            );

            Some(TransferResult::Ok(transaction_id.to_string()))
        })
        .collect()
}

// ==== ICRC-37 EXTENSION METHODS ====

// ICRC-37 methods for token approvals
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn icrc37_approve_tokens(args: Vec<ApprovalArgs>) -> Vec<Option<TransferResult>> {
    args.into_iter()
        .map(|arg| {
            let caller_principal = caller();
            let token_id = arg.token_id;
            let spender_principal = arg.spender.owner;

            // Check if token exists
            if !NFTS.with(|nfts| nfts.borrow().contains_key(&token_id)) {
                return Some(TransferResult::Err(TransferError::NotFound));
            }

            let token_owner = NFTS.with(|nfts| {
                nfts.borrow()
                    .get(&token_id)
                    .map(|nft| nft.owner.owner)
                    .unwrap_or_else(|| Principal::anonymous())
            });

            if token_owner != caller_principal
                || caller_principal == Principal::anonymous()
                || spender_principal == Principal::anonymous()
            {
                return Some(TransferResult::Err(TransferError::Unauthorized));
            }

            let timestamp = arg.created_at_time.unwrap_or_else(time);

            let approval_info = ApprovalInfo {
                spender: spender_principal,
                token_id,
                expires_at: arg.expires_at,
                created_at: timestamp,
            };

            TOKEN_APPROVALS.with(|approvals| {
                approvals
                    .borrow_mut()
                    .entry(token_id)
                    .or_default()
                    .insert(spender_principal, approval_info);
            });

            // Record the approval in the transaction log
            let expires_str = match arg.expires_at {
                Some(exp) => format!(" expires_at:{}", exp),
                None => " no_expiry".to_string(),
            };

            let transaction_id = record_transaction(
                "approve_token",
                token_id,
                caller_principal,
                spender_principal,
                None,
                None,
                arg.memo.clone(),
                format!(
                    "approve:token_{} spender:{}{}",
                    token_id, spender_principal, expires_str
                ),
            );

            Some(TransferResult::Ok(transaction_id.to_string()))
        })
        .collect()
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn icrc37_approve_collection(args: ApprovalCollectionArgs) -> Option<TransferResult> {
    let caller_principal = caller();
    let spender_principal = args.spender.owner;

    // Check for self-approval (unnecessary but could be problematic)
    if caller_principal == Principal::anonymous() || spender_principal == Principal::anonymous() {
        return Some(TransferResult::Err(TransferError::Unauthorized));
    }
    if caller_principal == spender_principal {
        return Some(TransferResult::Err(TransferError::GenericError {
            error_code: Nat::from(1u8),
            message: "Self-approval is unnecessary".to_string(),
        }));
    }

    let timestamp = args.created_at_time.unwrap_or_else(time);

    // Create a dummy approval info (token_id is not relevant for collection approval)
    let approval_info = ApprovalInfo {
        spender: spender_principal,
        token_id: 0, // Not used for collection approval
        expires_at: args.expires_at,
        created_at: timestamp,
    };

    // Add to collection approvals
    COLLECTION_APPROVALS.with(|approvals| {
        approvals
            .borrow_mut()
            .entry(caller_principal)
            .or_default()
            .insert(spender_principal, approval_info);
    });

    // Record the collection approval in the transaction log - using 0 as token_id for collection approval
    let expires_str = match args.expires_at {
        Some(exp) => format!(" expires_at:{}", exp),
        None => " no_expiry".to_string(),
    };

    let transaction_id = record_transaction(
        "approve_collection",
        0,
        caller_principal,
        spender_principal,
        None,
        None,
        args.memo.clone(),
        format!(
            "approve:collection spender:{}{}",
            spender_principal, expires_str
        ),
    );

    Some(TransferResult::Ok(transaction_id.to_string()))
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc37_is_approved(from: Account, spender: Account, token_id: u64) -> bool {
    let spender_principal = spender.owner;
    let from_principal = from.owner;
    if !NFTS.with(|nfts| {
        nfts.borrow()
            .get(&token_id)
            .is_some_and(|n| n.owner.owner == from_principal)
    }) {
        return false;
    }

    // Check token-specific approval
    let token_approved = TOKEN_APPROVALS.with(|approvals| {
        approvals
            .borrow()
            .get(&token_id)
            .and_then(|spender_map| spender_map.get(&spender_principal))
            .map(|approval_info| {
                // Check if approval has expired
                match approval_info.expires_at {
                    Some(expires_at) => expires_at > time(),
                    None => true, // No expiration means it's valid
                }
            })
            .unwrap_or(false)
    });

    if token_approved {
        return true;
    }

    // Check collection-wide approval
    COLLECTION_APPROVALS.with(|approvals| {
        approvals
            .borrow()
            .get(&from_principal)
            .and_then(|spender_map| spender_map.get(&spender_principal))
            .map(|approval_info| {
                // Check if approval has expired
                match approval_info.expires_at {
                    Some(expires_at) => expires_at > time(),
                    None => true, // No expiration means it's valid
                }
            })
            .unwrap_or(false)
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc37_listing_eligibility(
    from: Account,
    spender: Account,
    token_id: u64,
) -> ListingEligibility {
    let owner_matches = NFTS.with(|nfts| {
        nfts.borrow()
            .get(&token_id)
            .map(|nft| nft.owner.owner == from.owner)
            .unwrap_or(false)
    });

    let marketplace_approved = icrc37_is_approved(from, spender, token_id);

    ListingEligibility {
        owner_matches,
        marketplace_approved,
    }
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn icrc37_transfer_from(args: Vec<TransferFromArgs>) -> Vec<Option<TransferResult>> {
    args.into_iter()
        .map(|arg| {
            let caller_principal = caller();
            let token_id = arg.token_id;
            let from_principal = arg.from.owner;
            let to_principal = arg.to.owner;

            // Verify token exists
            let owner = match NFTS.with(|nfts| nfts.borrow().get(&token_id).map(|n| n.owner.owner))
            {
                Some(owner) => owner,
                None => return Some(TransferResult::Err(TransferError::NotFound)),
            };

            // Check that the from account owns the token
            if owner != from_principal
                || caller_principal == Principal::anonymous()
                || mint::reserved(token_id)
            {
                return Some(TransferResult::Err(TransferError::Unauthorized));
            }

            let is_approved = icrc37_is_approved(
                Account {
                    owner: from_principal,
                    subaccount: None,
                },
                Account {
                    owner: caller_principal,
                    subaccount: None,
                },
                token_id,
            );

            if !is_approved {
                return Some(TransferResult::Err(TransferError::Unauthorized));
            }

            change_owner(token_id, from_principal, arg.to, time());
            let (sale_amount, sale_fee) = history::parse_sale_memo(&arg.memo);
            let transaction_id = record_transaction(
                "transfer_from",
                token_id,
                from_principal,
                to_principal,
                sale_amount,
                sale_fee,
                arg.memo.clone(),
                format!(
                    "transfer_from:token_{} via_spender:{}",
                    token_id, caller_principal
                ),
            );

            Some(TransferResult::Ok(transaction_id.to_string()))
        })
        .collect()
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_transaction_history(token_id: u64) -> Vec<TransferRecord> {
    NFTS.with(|nfts| {
        nfts.borrow()
            .get(&token_id)
            .map(|nft| nft.transfer_history.clone())
            .unwrap_or_default()
    })
}

// Check if minting is currently active
// Keep ownership, history, the reverse index and token approvals in sync.
pub(super) fn change_owner(id: u64, from: Principal, to: Account, timestamp: u64) {
    let recipient = to.owner;
    NFTS.with(|nfts| {
        let mut nfts = nfts.borrow_mut();
        let nft = nfts.get_mut(&id).expect("Missing inventory");
        assert_eq!(nft.owner.owner, from);
        nft.owner = to;
        nft.transfer_history.push(TransferRecord {
            from,
            to: recipient,
            timestamp,
        });
    });
    OWNER_TOKENS.with(|index| {
        let mut index = index.borrow_mut();
        if let Some(tokens) = index.get_mut(&from) {
            tokens.retain(|&token| token != id);
        }
        index.entry(recipient).or_default().push(id);
    });
    TOKEN_APPROVALS.with(|a| a.borrow_mut().remove(&id));
}
