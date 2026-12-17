# API and permissions

The [Candid service](../icrc37plus_token_backend.did) defines all 55 methods and the optional install record. The tables group them by purpose. A query reads the current state. An update may change state or make a ledger call. Inspect the returned variant even when the call succeeds at the transport layer.

## Roles

The installer becomes the first System admin and enters the whitelist. Controller permissions and application roles are separate.

| Caller | Authority |
| --- | --- |
| Public | Read public queries and request a consent message |
| Authenticated principal | Mint under an eligible schedule, transfer owned tokens, approve spenders |
| Approved spender | Transfer from the specified current owner while authorization is valid |
| Functional or System admin | Manage collection settings, pricing, schedules, whitelist, media and archive references |
| System admin | Also manage roles, configure royalties, load metadata, assign or airdrop inventory, issue refunds and send ICP payouts |

Functional admins can enable free minting, change the payment ledger and replace served files. Grant this role only to trusted operators. Whitelist membership grants eligibility for restricted schedules only.

## Access and administration

| Method | Mode and caller | Behavior |
| --- | --- | --- |
| `whoami` | Public query | Return the caller principal |
| `get_admins`, `is_admin_type` | Public query | List admins or test exact role membership |
| `add_admin` | System update | Insert or change a role and whitelist the account. Reject anonymous admins and demotion of the final System admin |
| `remove_admin` | System update | Remove a role. The final System admin is protected. Whitelist membership remains separate |
| `is_whitelisted` | Public query | Check one principal |
| `add_to_whitelist`, `remove_from_whitelist` | Admin update | Change a vector of principals |
| `get_system_info` | Public query | Read cycles, stable memory pages, time and canister ID. Status is a constant and heap size is a placeholder zero |

## Collection and token reads

All methods in this table are public queries.

| Method | Behavior |
| --- | --- |
| `icrc7_name`, `icrc7_symbol`, `icrc7_description` | Read the collection identity |
| `icrc7_collection_metadata` | Return key/value entries for identity, supply, artwork, limits, optional royalties and System admin principals |
| `icrc7_supported_standards` | Return the implementation's advertised ICRC names and URLs |
| `icrc7_total_supply` | Count every stored NFT, including canister inventory |
| `icrc7_owner_of` | Return an optional account for each requested ID in input order |
| `icrc7_token_metadata` | Return optional name, description and image entries per ID. Additional stored fields are outside this projection |
| `icrc7_balance_of` | Return a count for each supplied owner principal |
| `icrc7_tokens`, `icrc7_tokens_of` | List sorted IDs globally or by owner. The first pagination argument skips that many entries. Default page size is 10 and maximum is 100 |
| `get_all_holders_and_nfts` | Return the full reverse index, including inventory and potentially empty owner lists. Prefer paged reads for large collections |

Three supply values have different meanings. The supply query counts stored IDs. The metadata key `icrc7:total_supply` reports the configured cap or zero if absent. The key `icrc7:total_minted` counts NFTs currently held outside the canister. Returning an NFT to the canister makes it available for distribution again.

## Transfers, approvals and consent

| Method | Mode and caller | Behavior |
| --- | --- | --- |
| `icrc7_transfer` | Owner update | Transfer a vector of tokens directly |
| `icrc37_approve_tokens` | Owner update | Grant or replace approval for each token and spender pair |
| `icrc37_approve_collection` | Holder update | Authorize a spender across the caller's current and future holdings. Reject self-approval |
| `icrc37_is_approved` | Public query | Check current ownership and a live token or collection approval |
| `icrc37_listing_eligibility` | Public query | Report `owner_matches` and `marketplace_approved` separately |
| `icrc37_transfer_from` | Spender update | Recheck ownership and approval, transfer the token, then log any parsed sale memo |
| `icrc21_canister_call_consent_message` | Public update | Generate a method-level message and echo language metadata. Empty method names fail. Unknown methods get generic wording. Arguments are not decoded or validated |

Token and transfer batches return one optional result per item. Successful entries contain a decimal local transaction ID as text. Handle `Unauthorized` and `NotFound` per item. Other entries in the same batch can succeed. The code advertises batch sizes of 100 reads and 20 writes but does not consistently enforce them.

The owner index and approval keys use principals. Subaccounts do not isolate balances or spending authority. Approval expiry is an absolute nanosecond timestamp. A missing expiry gives indefinite access. A transfer clears every token-level spender on that ID. Collection approvals remain with the granting principal. There is no dedicated revoke endpoint. To invalidate a grant, submit the same approval with a past expiry and check both scopes. An unexpired collection grant still authorizes a token whose individual approval expired.

## Distribution and funds

| Method | Mode and caller | Behavior |
| --- | --- | --- |
| `update_collection_details` | Admin update | Patch supplied fields. A supplied schedule vector replaces the full list. Royalty fields require System authority |
| `batch_set_nft_metadata` | System update | Insert canister-owned inventory or replace existing metadata while preserving ownership |
| `admin_assign_token_owner` | System update | Assign a specified available ID to an account |
| `airdrop_nfts` | System update | Allocate one available token per recipient, including repeated recipients |
| `update_mint_schedule` | Admin update | Upsert by name, replace the bundle list and patch supplied optional settings |
| `remove_mint_schedule` | Admin update | Delete the named schedule or return an error if missing |
| `get_mint_schedules` | Public query | List configured schedules, including inactive ones |
| `is_minting_active` | Public query | Return public and restricted window flags plus current time. Does not check inventory or a specific buyer |
| `get_available_bundles` | Public query | List open schedules and prices for a supplied principal |
| `mint`, `mint_bundle` | Eligible buyer update | Allocate one or multiple available IDs after eligibility and payment checks |
| `admin_refund_payment` | System update | Send an explicit amount from the canister to a principal through a selected ledger |
| `admin_transfer_icp_to_royalty_recipient` | System update | Send an explicit ICP amount to the configured royalty recipient through the default ledger |

Both payout methods return a ledger block height. The royalty rate is metadata in basis points. The contract does not deduct a royalty automatically on secondary transfers. A refund is a discretionary transfer with no built-in link to the original sale. Reconcile recipient, amount, fee and payment history before submitting one.

## History

| Method | Mode and caller | Behavior |
| --- | --- | --- |
| `get_transaction_history` | Public query | Read a token's ownership changes. Unknown IDs return an empty list |
| `icrc3_get_transactions` | Public query | Read local transactions in insertion order by zero-based offset with the total count. Default length is 10, capped at 100 |
| `icrc3_get_transaction` | Public query | Find a local transaction by ID |
| `icrc3_get_archives` | Public query | Read configured archive ranges |
| `manage_archives` | Admin update | Optionally clear existing references, then append supplied ranges |

The log includes transfers, approvals, allocation, payments and selected administration events. Payment and collection events can use zero as a placeholder even when token 0 exists. Interpret `kind` and `operation` together. Archive references neither move transactions nor fetch remote history. The log provides no certified block chain or complete audit of every state change.

## Media

| Method | Mode and caller | Behavior |
| --- | --- | --- |
| `upload` | Admin update | Store or overwrite a key. Returns SVG text or a binary upload message |
| `chunk_upload_init` | Admin update | Start or replace a temporary upload by key. Returns the selected key |
| `chunk_upload` | Admin update | Store a zero-based chunk. Receiving the last missing chunk automatically assembles the file |
| `chunk_upload_status` | Admin query | Report progress for a pending upload |
| `get_asset_info`, `list_assets` | Public query | Read a single metadata record or all asset metadata |
| `delete_asset` | Admin update | Remove a stored asset by key |
| `http_request` | Public query | Serve assets or layered SVGs, handle preflight, cache validation and download requests |
| `http_request_streaming_callback` | Public query | Fetch the next page of a stored asset using the response token |

See the [integration examples](INTEGRATION.md) for payment selection, transfer memos and asset keys.
