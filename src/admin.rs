use super::*;

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn whoami() -> Principal {
    caller()
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn add_admin(user: Principal, admin_type: AdminType) -> Result<(), String> {
    let caller = caller();

    if !is_system_admin(caller) {
        return Err("Unauthorized: Only system admins can add new admins".to_string());
    }

    if user == Principal::anonymous() {
        return Err("An admin must be authenticated".into());
    }
    if user == caller && admin_type == AdminType::Functional && count_system_admins() == 1 {
        return Err("Cannot demote the last system admin".into());
    }
    let admin_type_clone = admin_type.clone();
    ADMINS.with(|admins| {
        admins.borrow_mut().insert(user, admin_type);
    });

    // Also add to whitelist automatically
    WHITELIST.with(|whitelist| {
        whitelist.borrow_mut().insert(user, true);
    });

    // Record admin addition transaction
    record_transaction(
        "admin_add",
        0,
        caller,
        user,
        None,
        None,
        None,
        format!("add_admin:{} type:{:?}", user, admin_type_clone),
    );

    Ok(())
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn remove_admin(user: Principal) -> Result<(), String> {
    let caller = caller();

    if !is_system_admin(caller) {
        return Err("Unauthorized: Only system admins can remove admins".to_string());
    }

    // Cannot remove yourself if you're the only system admin
    if user == caller && count_system_admins() <= 1 {
        return Err("Cannot remove the last system admin".to_string());
    }

    // Remove the admin
    ADMINS.with(|admins| {
        admins.borrow_mut().remove(&user);
    });

    // Record admin removal transaction
    record_transaction(
        "admin_remove",
        0,
        caller,
        user,
        None,
        None,
        None,
        format!("remove_admin:{}", user),
    );

    Ok(())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_admins() -> Vec<Admin> {
    ADMINS.with(|admins| {
        admins
            .borrow()
            .iter()
            .map(|(owner, admin_type)| Admin {
                owner: *owner,
                admin_type: admin_type.clone(),
            })
            .collect()
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn is_admin_type(user: Principal, required_type: AdminType) -> bool {
    ADMINS.with(|admins| admins.borrow().get(&user) == Some(&required_type))
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn add_to_whitelist(users: Vec<Principal>) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can add users to whitelist".to_string());
    }

    WHITELIST.with(|whitelist| {
        let mut whitelist_mut = whitelist.borrow_mut();
        for user in users {
            whitelist_mut.insert(user, true);
        }
    });

    Ok(())
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn remove_from_whitelist(users: Vec<Principal>) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can remove users from whitelist".to_string());
    }

    WHITELIST.with(|whitelist| {
        let mut whitelist_mut = whitelist.borrow_mut();
        for user in users {
            whitelist_mut.remove(&user);
        }
    });

    Ok(())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
pub(super) fn is_whitelisted(user: Principal) -> bool {
    WHITELIST.with(|whitelist| whitelist.borrow().get(&user).copied().unwrap_or(false))
}

// Helper functions for admin checks
pub(super) fn is_admin(user: Principal) -> bool {
    ADMINS.with(|admins| admins.borrow().contains_key(&user))
}

pub(super) fn is_system_admin(user: Principal) -> bool {
    ADMINS.with(|admins| admins.borrow().get(&user) == Some(&AdminType::System))
}

// Helper to count system admins
fn count_system_admins() -> usize {
    ADMINS.with(|admins| {
        admins
            .borrow()
            .iter()
            .filter(|(_, admin_type)| **admin_type == AdminType::System)
            .count()
    })
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn update_collection_details(args: UpdateCollectionDetailsArgs) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can update collection details".to_string());
    }

    if (args.royalties.is_some() || args.royalty_recipient.is_some()) && !is_system_admin(caller) {
        return Err("Only system admins may configure royalties".into());
    }
    if args.royalties.is_some_and(|bp| bp > 10_000) {
        return Err("Royalty exceeds 10000 basis points".into());
    }
    if args.supply_cap.is_some() {
        let nft_count = NFTS.with(|nfts| nfts.borrow().len());
        let current_supply_cap = COLLECTION_DETAILS.with(|details| details.borrow().supply_cap);

        // Allow supply_cap updates if:
        // 1. No NFTs exist yet (nft_count == 0), OR
        // 2. Current supply_cap is less than actual NFT count (indicates pre-loaded NFTs)
        if nft_count > 0 {
            if let Some(current_cap) = current_supply_cap {
                if current_cap >= nft_count as u64 {
                    return Err("Cannot modify supply cap after minting has started".to_string());
                }
                // Allow update if current_cap < nft_count (pre-loaded scenario)
            } else {
                return Err("Cannot modify supply cap after minting has started".to_string());
            }
        }
    }

    // Update the collection details
    COLLECTION_DETAILS.with(|details| {
        let mut details_ref = details.borrow_mut();

        if let Some(name) = args.name {
            details_ref.name = name;
        }

        if let Some(symbol) = args.symbol {
            details_ref.symbol = symbol;
        }

        if let Some(description) = args.description {
            details_ref.description = description;
        }

        if let Some(supply_cap) = args.supply_cap {
            details_ref.supply_cap = Some(supply_cap);
        }

        if let Some(external_url) = args.external_url {
            details_ref.external_url = external_url;
        }

        if let Some(image) = args.image {
            details_ref.image = Some(image);
        }

        if let Some(background_color) = args.background_color {
            details_ref.background_color = Some(background_color);
        }

        // Update royalty information
        if let Some(royalties) = args.royalties {
            details_ref.royalties = Some(royalties);
        }

        if let Some(royalty_recipient) = args.royalty_recipient {
            details_ref.royalty_recipient = Some(royalty_recipient);
        }

        // Update extended metadata fields
        if let Some(banner_image) = args.banner_image {
            details_ref.banner_image = Some(banner_image);
        }

        if let Some(featured_image) = args.featured_image {
            details_ref.featured_image = Some(featured_image);
        }

        if let Some(collection_info) = args.collection_info {
            details_ref.collection_info = Some(collection_info);
        }

        // Update pricing settings
        if let Some(pricing_enabled) = args.pricing_enabled {
            details_ref.pricing_enabled = pricing_enabled;
        }

        if let Some(mint_schedules) = args.mint_schedules {
            details_ref.mint_schedules = mint_schedules;
        }
    });

    // Record collection update transaction
    let caller_principal = caller;
    record_transaction(
        "admin_update",
        0,
        caller_principal,
        ic_cdk::api::id(),
        None,
        None,
        None,
        "update_collection_details".to_string(),
    );

    Ok(())
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn update_mint_schedule(args: UpdateMintScheduleArgs) -> Result<(), String> {
    let caller = caller();
    let schedule_name = args.name.clone(); // Clone for use in log message

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can update mint schedules".to_string());
    }

    if args.bundle_prices.iter().any(|b| b.quantity == 0) {
        return Err("Bundle quantity must be positive".into());
    }
    if args.name.is_empty() {
        return Err("Schedule name cannot be empty".to_string());
    }

    // Validate time range if both are provided
    if let (Some(start), Some(end)) = (args.start_time, args.end_time) {
        if end <= start {
            return Err("End time must be after start time".to_string());
        }
    }

    COLLECTION_DETAILS.with(|details| {
        let mut details_ref = details.borrow_mut();

        // Try to find an existing schedule with this name
        let existing_schedule = details_ref
            .mint_schedules
            .iter_mut()
            .find(|s| s.name == args.name);

        if let Some(schedule) = existing_schedule {
            // Update existing schedule
            schedule.bundle_prices = args.bundle_prices;

            if let Some(start) = args.start_time {
                schedule.start_time = Some(start);
            }

            if let Some(end) = args.end_time {
                schedule.end_time = Some(end);
            }

            if let Some(active) = args.active {
                schedule.active = active;
            }

            if let Some(whitelist_only) = args.whitelist_only {
                schedule.whitelist_only = whitelist_only;
            }

            if let Some(token_canister_id) = args.token_canister_id {
                schedule.token_canister_id = Some(token_canister_id);
            }

            if let Some(token_fee) = args.token_fee {
                schedule.token_fee = Some(token_fee);
            }
        } else {
            // Add new schedule
            details_ref.mint_schedules.push(MintSchedule {
                name: args.name,
                bundle_prices: args.bundle_prices,
                start_time: args.start_time,
                end_time: args.end_time,
                active: args.active.unwrap_or(false),
                whitelist_only: args.whitelist_only.unwrap_or(false),
                token_canister_id: args.token_canister_id, // Use specified token or None for default ICP
                token_fee: args.token_fee, // Use specified fee or None for default fee
            });
        }
    });

    // Record mint schedule update transaction
    let caller_principal = caller;
    record_transaction(
        "admin_schedule",
        0,
        caller_principal,
        ic_cdk::api::id(),
        None,
        None,
        None,
        format!("update_mint_schedule:{}", schedule_name),
    );

    Ok(())
}

// Remove a mint schedule
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn remove_mint_schedule(name: String) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can remove mint schedules".to_string());
    }

    if name.is_empty() {
        return Err("Schedule name cannot be empty".to_string());
    }

    COLLECTION_DETAILS.with(|details| {
        let mut details_ref = details.borrow_mut();
        let initial_len = details_ref.mint_schedules.len();

        details_ref.mint_schedules.retain(|s| s.name != name);

        if details_ref.mint_schedules.len() == initial_len {
            return Err(format!("No schedule with name '{}' found", name));
        }

        Ok(())
    })?;

    // Record mint schedule removal transaction
    let caller_principal = caller;
    record_transaction(
        "admin_schedule",
        0,
        caller_principal,
        ic_cdk::api::id(),
        None,
        None,
        None,
        format!("remove_mint_schedule:{}", name),
    );

    Ok(())
}
