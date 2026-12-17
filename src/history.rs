use super::*;

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc3_get_transactions(request: GetTransactionsRequest) -> GetTransactionsResponse {
    let start = request.start.unwrap_or(0);
    let length = request.length.unwrap_or(10).min(100) as usize; // Cap at 100 transactions per request

    let transactions = TRANSACTIONS.with(|txs| {
        let txs = txs.borrow();
        let total = txs.len() as u64;
        let transactions = txs
            .iter()
            .skip(start as usize)
            .take(length)
            .cloned()
            .collect::<Vec<_>>();

        GetTransactionsResponse {
            transactions,
            total,
        }
    });

    transactions
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc3_get_archives() -> Vec<ArchiveInfo> {
    ARCHIVES.with(|archives| archives.borrow().clone())
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn icrc3_get_transaction(transaction_id: u64) -> Option<Transaction> {
    TRANSACTIONS.with(|txs| {
        txs.borrow()
            .iter()
            .find(|tx| tx.transaction_id == transaction_id)
            .cloned()
    })
}

// Admin endpoint to manage archives
#[cfg_attr(test, candid::candid_method(update))]
#[update]
fn manage_archives(archives: Vec<ArchiveInfo>, clear: bool) -> Result<(), String> {
    let caller = caller();

    if !is_admin(caller) {
        return Err("Unauthorized: Only admins can manage archives".to_string());
    }

    if clear {
        // Clear all existing archives
        ARCHIVES.with(|archives| {
            archives.borrow_mut().clear();
        });
    }

    // Add new archives to existing list
    if !archives.is_empty() {
        ARCHIVES.with(|archive_store| {
            let mut archive_mut = archive_store.borrow_mut();
            for archive in archives {
                archive_mut.push(archive);
            }
        });
    }

    Ok(())
}

pub(super) fn parse_sale_memo(memo: &Option<Vec<u8>>) -> (Option<Nat>, Option<Nat>) {
    let memo_bytes = match memo {
        Some(bytes) => bytes,
        None => return (None, None),
    };

    let memo_str = match std::str::from_utf8(memo_bytes) {
        Ok(text) => text,
        Err(_) => return (None, None),
    };

    let mut amount: Option<Nat> = None;
    let mut fee: Option<Nat> = None;

    for part in memo_str.split(';') {
        let mut iter = part.splitn(2, '=');
        let key = iter.next().unwrap_or("").trim();
        let value = iter.next().unwrap_or("").trim();

        if value.is_empty() {
            continue;
        }

        match key {
            "sale_amount" => {
                if let Ok(parsed) = value.parse::<u64>() {
                    amount = Some(Nat::from(parsed));
                }
            }
            "sale_fee" => {
                if let Ok(parsed) = value.parse::<u64>() {
                    fee = Some(Nat::from(parsed));
                }
            }
            _ => {}
        }
    }

    (amount, fee)
}

// Helper function to record transactions in the log
pub(super) fn record_transaction(
    kind: &str,
    token_id: u64,
    from: Principal,
    to: Principal,
    amount: Option<Nat>,
    fee: Option<Nat>,
    memo: Option<Vec<u8>>,
    operation: String,
) -> u64 {
    let transaction_id = TRANSACTION_ID_COUNTER.with(|counter| {
        let id = *counter.borrow();
        *counter.borrow_mut() += 1;
        id
    });

    let timestamp = time();

    let transaction = Transaction {
        kind: kind.to_string(),
        timestamp,
        token_id,
        from,
        to,
        amount,
        fee,
        memo,
        operation,
        transaction_id,
    };

    TRANSACTIONS.with(|txs| {
        txs.borrow_mut().push(transaction);
    });

    transaction_id
}

// ==== TESTING FUNCTIONS ====

// Get the caller's principal ID - useful for testing
