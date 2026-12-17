use super::*;

use payments::{collect_payment, get_default_token_canister};
use std::collections::HashSet;

thread_local! {
    // A ledger call yields execution. Keep the selected NFTs out of other allocations.
    static RESERVED: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

pub(super) fn reserved(id: u64) -> bool {
    RESERVED.with(|r| r.borrow().contains(&id))
}
pub(super) fn has_reservations() -> bool {
    RESERVED.with(|r| !r.borrow().is_empty())
}

struct Reservation(Vec<u64>);

impl Drop for Reservation {
    fn drop(&mut self) {
        RESERVED.with(|r| {
            let mut pending = r.borrow_mut();
            for id in &self.0 {
                pending.remove(id);
            }
        });
    }
}

fn inventory(quantity: u64, cap: Option<u64>) -> Result<Vec<u64>, String> {
    if quantity == 0 {
        return Err("Quantity must be positive".into());
    }
    let canister = ic_cdk::id();
    NFTS.with(|store| {
        let store = store.borrow();
        let mut available = Vec::new();
        let mut allocated = 0;
        for (&id, nft) in store.iter() {
            if nft.owner.owner != canister || reserved(id) {
                allocated += 1;
            } else if (available.len() as u64) < quantity {
                available.push(id);
            }
        }
        if cap.is_some_and(|max| quantity > max.saturating_sub(allocated)) {
            return Err("Requested quantity exceeds supply cap".into());
        }
        if available.len() as u64 != quantity {
            return Err("Not enough unminted NFTs available".into());
        }
        Ok(available)
    })
}

fn assign(id: u64, to: Account) {
    ledger::change_owner(id, ic_cdk::id(), to, time());
}

impl MintSchedule {
    fn open(&self, now: u64) -> bool {
        self.active
            && self.start_time.is_none_or(|start| now >= start)
            && self.end_time.is_none_or(|end| now <= end)
    }
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_mint_schedules() -> Vec<MintSchedule> {
    COLLECTION_DETAILS.with(|d| d.borrow().mint_schedules.clone())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn is_minting_active() -> (bool, bool, u64) {
    let now = time();
    COLLECTION_DETAILS.with(|details| {
        let d = details.borrow();
        let active = |restricted| {
            d.pricing_enabled
                && d.mint_schedules
                    .iter()
                    .any(|s| s.open(now) && s.whitelist_only == restricted)
        };
        (active(false), active(true), now)
    })
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_available_bundles(user: Principal) -> Vec<(MintSchedule, Vec<BundlePrice>)> {
    let now = time();
    COLLECTION_DETAILS.with(|details| {
        let d = details.borrow();
        d.mint_schedules
            .iter()
            .filter(|s| {
                d.pricing_enabled && s.open(now) && (!s.whitelist_only || is_whitelisted(user))
            })
            .map(|s| (s.clone(), s.bundle_prices.clone()))
            .collect()
    })
}

// Exact bundles take precedence across schedules. Otherwise use the largest
// smaller bundle in the first eligible schedule and scale its unit price.
fn quote<'a>(quantity: u64, schedules: &[&'a MintSchedule]) -> Option<(&'a MintSchedule, Nat)> {
    for &s in schedules {
        if let Some(b) = s.bundle_prices.iter().find(|b| b.quantity == quantity) {
            return Some((s, b.price.clone()));
        }
    }
    for &s in schedules {
        if let Some(b) = s
            .bundle_prices
            .iter()
            .filter(|b| b.quantity > 0 && b.quantity < quantity)
            .max_by_key(|b| b.quantity)
        {
            return Some((
                s,
                b.price.clone() * Nat::from(quantity) / Nat::from(b.quantity),
            ));
        }
    }
    None
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
async fn mint(schedule_name: Option<String>) -> Result<u64, String> {
    execute_mint(1, schedule_name, false)
        .await
        .map(|ids| ids[0])
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
async fn mint_bundle(quantity: u64, schedule_name: Option<String>) -> Result<Vec<u64>, String> {
    execute_mint(quantity, schedule_name, true).await
}

async fn execute_mint(
    quantity: u64,
    name: Option<String>,
    bundle: bool,
) -> Result<Vec<u64>, String> {
    let buyer = caller();
    if buyer == Principal::anonymous() {
        return Err("Sign in before minting".into());
    }
    let now = time();
    let (price, ledger, fee, cap) = COLLECTION_DETAILS.with(|details| -> Result<_, String> {
        let d = details.borrow();
        if !d.pricing_enabled {
            return Err("Minting is not enabled".into());
        }
        let eligible: Vec<_> = d
            .mint_schedules
            .iter()
            .filter(|s| {
                s.open(now)
                    && name.as_ref().is_none_or(|n| n == &s.name)
                    && (!s.whitelist_only || is_whitelisted(buyer))
            })
            .collect();
        let (schedule, price) =
            quote(quantity, &eligible).ok_or("No eligible price for this quantity")?;
        Ok((
            price,
            schedule
                .token_canister_id
                .unwrap_or_else(get_default_token_canister),
            schedule.token_fee.clone(),
            d.supply_cap,
        ))
    })?;
    let ids = inventory(quantity, cap)?;
    let canister = ic_cdk::id();
    let mut fee_paid = None;
    if price > Nat::from(0u64) {
        RESERVED.with(|r| r.borrow_mut().extend(ids.iter().copied()));
        let _reservation = Reservation(ids.clone());
        let fee = fee.unwrap_or_else(|| Nat::from(10_000u64));
        let tx = collect_payment(buyer, ledger, price.clone(), fee.clone()).await?;
        fee_paid = Some(fee);
        record_transaction(
            "payment",
            0,
            buyer,
            canister,
            Some(price.clone()),
            fee_paid.clone(),
            None,
            format!("payment:{price} via_token:{ledger} ledger_tx:{tx} qty:{quantity}"),
        );
    }
    for &id in &ids {
        assign(
            id,
            Account {
                owner: buyer,
                subaccount: None,
            },
        );
    }
    let kind = if bundle { "mint_bundle" } else { "mint" };
    let operation = if bundle {
        format!(
            "mint_bundle:tokens_[{}]",
            ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
        )
    } else {
        format!("mint:token_{}", ids[0])
    };
    record_transaction(
        kind,
        ids[0],
        canister,
        buyer,
        Some(price),
        fee_paid,
        None,
        operation,
    );
    Ok(ids)
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn airdrop_nfts(recipients: Vec<Principal>) -> Result<Vec<u64>, String> {
    if !is_system_admin(caller()) {
        return Err("Only system admins can airdrop NFTs".into());
    }
    let ids = inventory(recipients.len() as u64, None)?;
    for (&id, owner) in ids.iter().zip(recipients) {
        assign(
            id,
            Account {
                owner,
                subaccount: None,
            },
        );
        record_transaction(
            "airdrop",
            id,
            ic_cdk::id(),
            owner,
            None,
            None,
            None,
            "airdropped_nft".into(),
        );
    }
    Ok(ids)
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn batch_set_nft_metadata(token_metadata_pairs: Vec<(u64, NFTMetadata)>) -> Result<(), String> {
    let caller = caller();
    if !is_system_admin(caller) {
        return Err("Unauthorized: Only system admins can call this function".to_string());
    }
    NFTS.with(|nfts_ref| {
        let mut nfts = nfts_ref.borrow_mut();
        OWNER_TOKENS.with(|owner_tokens_ref| {
            let mut owner_tokens = owner_tokens_ref.borrow_mut();
            for (token_id, new_metadata) in token_metadata_pairs {
                if let Some(nft) = nfts.get_mut(&token_id) {
                    // NFT exists, update its metadata
                    nft.metadata = new_metadata;
                } else {
                    // NFT does not exist, create a new one with canister as owner
                    let canister_account = Account {
                        owner: ic_cdk::id(), // Use the canister's own principal
                        subaccount: None,
                    };
                    let new_nft = NFT {
                        token_id,
                        owner: canister_account.clone(),
                        metadata: new_metadata,
                        created_at: ic_cdk::api::time(),
                        transfer_history: Vec::new(),
                    };
                    nfts.insert(token_id, new_nft);

                    // Add to canister's token list
                    owner_tokens
                        .entry(canister_account.owner)
                        .or_default()
                        .push(token_id);
                }
            }
            Ok(())
        })
    })
}

#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn admin_assign_token_owner(token_id: u64, new_owner: Account) -> Result<(), String> {
    let caller = caller();

    if !is_system_admin(caller) {
        return Err("Unauthorized: Only system admins can call this function".to_string());
    }

    if reserved(token_id) {
        return Err("Token reserved by a pending mint".into());
    }
    if !NFTS.with(|n| {
        n.borrow()
            .get(&token_id)
            .is_some_and(|nft| nft.owner.owner == ic_cdk::id())
    }) {
        return Err("Expected a canister-owned token".into());
    }
    let recipient = new_owner.owner;
    assign(token_id, new_owner);
    record_transaction(
        "admin_assign",
        token_id,
        ic_cdk::id(),
        recipient,
        None,
        None,
        None,
        "admin_token_assignment".into(),
    );
    Ok(())
}
