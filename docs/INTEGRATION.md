# Integration guide

## Local walkthrough

Use a fresh local replica and a non-anonymous development identity. Run from the repository root with Rust, the Wasm target and dfx installed. All commands target the local network. The installer has System privileges.

```sh
dfx start --background
dfx deploy --network local icrc37plus_token_backend --argument '(null)'
nft_call() {
  dfx canister call --network local icrc37plus_token_backend "$@"
}
nft_call whoami '()'
nft_call get_admins '()'
```

Configure the cap before loading inventory. A null install defaults to a cap of 1,000, disabled pricing, inactive Standard and Whitelist schedules, 500 royalty basis points and no recipient. Unspecified optional update fields retain their previous values.

```sh
nft_call update_collection_details '(record {
  name = opt "Studio Editions";
  symbol = opt "ART";
  supply_cap = opt 2;
  pricing_enabled = opt true
})'
nft_call batch_set_nft_metadata '(vec {
  record { 0; record {
    name = "Blue"; description = "First edition";
    image_url = "/0.svg"; is_layered = true;
    layers = opt vec { "base:blue.svg" }
  }};
  record { 1; record {
    name = "Green"; description = "Second edition";
    image_url = "/asset/green.svg"; is_layered = false
  }}
})'
nft_call update_mint_schedule '(record {
  name = "Standard"; active = opt true;
  bundle_prices = vec { record { quantity = 1; price = 0 } }
})'
nft_call is_minting_active '()'
nft_call mint '(opt "Standard")'
nft_call icrc7_owner_of '(vec { 0; 1 })'
nft_call icrc3_get_transactions '(record { start = opt 0; length = opt 10 })'
```

Expect the public window to be active and the restricted window to be inactive. Mint returns the assigned ID. Either inventory ID may be chosen. One owner should now be the buyer and the other the canister. These sample paths illustrate the media convention. Upload the referenced artwork separately.

A non-null installation can supply `collection_details`, historical `transactions`, `nft_metadata` and full `nfts`. Metadata-only initialization assigns ownership to the installer. Full NFT records override matching metadata entries and must have matching outer and inner IDs. For sellable inventory, use the batch method after installation. Set the cap before loading NFTs. An existing cap below the stored count can be corrected. Manual assignments and airdrops bypass the sale cap.

## Paid minting

1. Configure the ledger principal, token fee and prices on a named schedule. Amounts use integer ledger base units. An omitted ledger selects the built-in ICP ledger. An omitted fee defaults to 10,000 units. For other ledgers, supply both fields explicitly.
2. Check the active window and whitelist, then call `get_available_bundles` for the intended buyer. Times use nanoseconds since the Unix epoch, with inclusive bounds. An active schedule still requires the collection pricing flag.
3. Approve the NFT canister's default account as the ICRC-2 spender on the selected ledger. The buyer needs allowance for at least price plus transfer fee. Account separately for any fee charged by the ledger for approval.
4. Call `mint` or `mint_bundle` as that buyer. Pass the schedule name to avoid ambiguity. Read the returned ID or vector and verify ownership.

### Price selection

An exact quantity match wins across eligible schedules in configured order. Otherwise the first schedule with a smaller positive bundle supplies its largest applicable tier. The price is the integer quotient of `tier_price × requested_quantity / tier_quantity`. For a bundle of 3 costing 100 units, a request for 5 costs 166 units. A request below every tier fails. Price, ledger and fee come from the same schedule.

```mermaid
sequenceDiagram
    participant B as Buyer
    participant N as NFT canister
    participant L as Payment ledger
    B->>L: Approve N for price plus fee
    B->>N: Request quantity and schedule
    N->>N: Check eligibility, cap and inventory
    N->>N: Reserve selected IDs
    N->>L: icrc2_allowance
    L-->>N: Allowance and expiry
    alt Sufficient allowance
        N->>L: icrc2_transfer_from
        L-->>N: Block height or failure
    end
    alt Payment confirmed
        N->>N: Log payment and assign reserved IDs
        N-->>B: Assigned IDs
    else Payment failed
        N->>N: Release reservations
        N-->>B: Error
    end
```

Free mints skip all ledger calls. Reservations prevent competing mints and administrative allocations from using the same stock during an outstanding payment. Inter-canister calls can leave the ledger and local state at different stages. If a response is ambiguous, check ledger history, local transactions and ownership before retrying. The contract has no automatic refund or payment reconciliation service.

## Marketplace flow

Use distinct owners and spenders. These Candid templates use placeholder principal strings. Substitute valid development principals before calling. The owner first calls `icrc37_approve_tokens` for token 7. Use an explicit future expiry in a real client.

```candid
(vec { record {
  token_id = 7;
  spender = record { owner = principal "<spender>" };
  expires_at = opt 2000000000000000000
} })
```

The marketplace queries `icrc37_listing_eligibility` with the owner account, spender account and ID. Check both booleans. Approval can change after this query. The spender then calls `icrc37_transfer_from`.

```candid
(vec { record {
  token_id = 7;
  from = record { owner = principal "<owner>" };
  to = record { owner = principal "<buyer>" };
  memo = opt blob "sale_amount=125000000;sale_fee=10000"
} })
```

The memo parser accepts unsigned decimal 64-bit values under the two shown keys. These are caller-supplied annotations. A successful NFT transfer does not prove that a sale settled. Verify payment separately. Transaction IDs in the returned results refer to the local history.

## Media and HTTP

Store a file with key `asset/blue.svg` to serve it at `/asset/blue.svg`. For a layered NFT, requests to `/0` and `/0.svg` render an SVG containing image references in layer order. A layer named `base:blue.svg` references `asset/blue.svg`. Uploaded artwork is served independently of the NFT metadata URL.

- Prefer raw bytes and explicit keys. For direct PNG and SVG uploads the canister also recognizes some legacy hex and Base64 image inputs.
- For large files, initialize with total and chunk sizes in bytes. Supply zero-based chunks of the declared length, with a shorter final chunk where necessary. If a chunk's length differs, the uploader attempts Base64 decoding and validates the resulting size. At most 65,536 chunks are accepted.
- Chunks may arrive out of order. A repeated index replaces its data. When the last missing chunk arrives, the temporary entry is removed. Check `get_asset_info` for the completed file. Restart incomplete uploads after an upgrade.
- Stored files support `?download=true`, permissive CORS, one-hour cache hints and ETags derived from modification time and size. Large files use 1,900,000-byte response pages. Follow each callback token until absent. Avoid overwriting a key during streaming.
- Generated SVG responses are inline. Keep them small. Responses are uncertified. Use trusted content and avoid serving arbitrary active documents under a sensitive application origin.
