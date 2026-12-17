use super::*;

#[cfg_attr(test, candid::candid_method(init))]
#[init]
fn init(initial_data: Option<InitializationData>) {
    let installer = caller();
    ADMINS.with(|a| a.borrow_mut().insert(installer, AdminType::System));
    WHITELIST.with(|w| w.borrow_mut().insert(installer, true));
    let Some(data) = initial_data else { return };
    if let Some(txs) = data.transactions {
        let next = txs
            .iter()
            .map(|tx| tx.transaction_id)
            .max()
            .map_or(0, |id| id.checked_add(1).expect("Transaction ID overflow"));
        TRANSACTION_ID_COUNTER.with(|n| *n.borrow_mut() = next);
        TRANSACTIONS.with(|t| *t.borrow_mut() = txs);
    }
    if let Some(details) = data.collection_details {
        COLLECTION_DETAILS.with(|c| *c.borrow_mut() = details);
    }
    NFTS.with(|store| {
        let mut store = store.borrow_mut();
        // Preserve installer ownership for metadata-only initialization.
        for item in data.nft_metadata.unwrap_or_default() {
            store.insert(
                item.token_id,
                NFT {
                    token_id: item.token_id,
                    owner: Account {
                        owner: installer,
                        subaccount: None,
                    },
                    metadata: item.metadata,
                    created_at: time(),
                    transfer_history: vec![],
                },
            );
        }
        for item in data.nfts.unwrap_or_default() {
            assert_eq!(item.token_id, item.nft.token_id, "Mismatched token ID");
            store.insert(item.token_id, item.nft);
        }
        OWNER_TOKENS.with(|index| {
            let mut index = index.borrow_mut();
            for (&id, nft) in store.iter() {
                index.entry(nft.owner.owner).or_default().push(id);
            }
        });
    });
}
// System functions for stable storage
#[pre_upgrade]
fn pre_upgrade() {
    assert!(
        !mint::has_reservations(),
        "Wait for pending mint payments before upgrading"
    );
    // Collect all state data first to avoid deep nesting

    let nfts = NFTS.with(|nfts| nfts.borrow().clone());
    let owner_tokens = OWNER_TOKENS.with(|owner_tokens| owner_tokens.borrow().clone());
    let whitelist = WHITELIST.with(|whitelist| whitelist.borrow().clone());
    let admins = ADMINS.with(|admins| admins.borrow().clone());
    let details = COLLECTION_DETAILS.with(|details| details.borrow().clone());
    let assets = ASSETS.with(|assets| assets.borrow().clone());
    let minted = MINTED_ASSETS.with(|minted| minted.borrow().clone());
    let token_approvals = TOKEN_APPROVALS.with(|token_approvals| token_approvals.borrow().clone());
    let collection_approvals =
        COLLECTION_APPROVALS.with(|collection_approvals| collection_approvals.borrow().clone());
    let transactions = TRANSACTIONS.with(|transactions| transactions.borrow().clone());
    let tx_counter = TRANSACTION_ID_COUNTER.with(|tx_counter| *tx_counter.borrow());
    let archives = ARCHIVES.with(|archives| archives.borrow().clone());

    // Save everything to stable storage
    ic_cdk::storage::stable_save((
        nfts,
        owner_tokens,
        whitelist,
        admins,
        details,
        assets,
        minted,
        token_approvals,
        collection_approvals,
        transactions,
        tx_counter,
        archives,
    ))
    .expect("Cannot save canister state");
}
#[post_upgrade]
fn post_upgrade() {
    type FullStateType = (
        HashMap<u64, NFT>,                                    // NFTS
        HashMap<Principal, Vec<u64>>,                         // OWNER_TOKENS
        HashMap<Principal, bool>,                             // WHITELIST
        HashMap<Principal, AdminType>,                        // ADMINS
        CollectionDetails,                                    // COLLECTION_DETAILS
        HashMap<String, Asset>,                               // ASSETS
        HashMap<String, bool>,                                // MINTED_ASSETS
        HashMap<u64, HashMap<Principal, ApprovalInfo>>,       // TOKEN_APPROVALS
        HashMap<Principal, HashMap<Principal, ApprovalInfo>>, // COLLECTION_APPROVALS
        Vec<Transaction>,                                     // TRANSACTIONS
        u64,                                                  // TRANSACTION_ID_COUNTER
        Vec<ArchiveInfo>,                                     // ARCHIVES
    );

    let (
        nfts,
        owner_tokens,
        whitelist,
        admins,
        details,
        assets,
        minted,
        token_approvals,
        collection_approvals,
        transactions,
        tx_counter,
        archives,
    ) = ic_cdk::storage::stable_restore::<FullStateType>().expect("Cannot restore canister state");
    NFTS.with(|n| *n.borrow_mut() = nfts);
    OWNER_TOKENS.with(|o| *o.borrow_mut() = owner_tokens);
    WHITELIST.with(|w| *w.borrow_mut() = whitelist);
    ADMINS.with(|a| *a.borrow_mut() = admins);
    COLLECTION_DETAILS.with(|c| *c.borrow_mut() = details);
    ASSETS.with(|a| *a.borrow_mut() = assets);
    MINTED_ASSETS.with(|m| *m.borrow_mut() = minted);
    TOKEN_APPROVALS.with(|t| *t.borrow_mut() = token_approvals);
    COLLECTION_APPROVALS.with(|c| *c.borrow_mut() = collection_approvals);
    TRANSACTIONS.with(|t| *t.borrow_mut() = transactions);
    TRANSACTION_ID_COUNTER.with(|c| *c.borrow_mut() = tx_counter);
    ARCHIVES.with(|a| *a.borrow_mut() = archives);
}
