# Architecture and operations

## Source map

| Module | Responsibility |
| --- | --- |
| [lib.rs](../src/lib.rs) | Shared Candid types, state, defaults, service generation and diagnostics |
| [ledger.rs](../src/ledger.rs) | Collection reads, transfers, approval lookup, consent text and ownership bookkeeping |
| [admin.rs](../src/admin.rs) | Roles, whitelist, settings and schedules |
| [mint.rs](../src/mint.rs) | Pricing, reservations, inventory, metadata writes and distribution |
| [payments.rs](../src/payments.rs) | ICRC-2 collection, ICRC-1 refunds and ICP payouts |
| [assets.rs](../src/assets.rs) | Media storage, chunk assembly, HTTP, streaming and SVG rendering |
| [history.rs](../src/history.rs) | Local transaction IDs, sale annotations, archive references and history reads |
| [lifecycle.rs](../src/lifecycle.rs) | Initialization, stable save and restore |

The NFT map is authoritative for ownership. The reverse index groups IDs by owner principal. Every normal ownership change updates that index, appends a transfer record and clears token-specific approvals. The transaction vector records application events independently of transfer history. A bundle produces one aggregate distribution event and individual token histories.

## State and upgrades

Ordinary state lives on the Wasm heap. Before upgrade, the canister clones and serializes a 12-element tuple to stable memory. The order is significant.

| Position | Contents |
| --- | --- |
| 1–4 | NFT records, owner index, whitelist, admin roles |
| 5–7 | Collection settings including schedules, stored assets, legacy minted-assets map |
| 8–9 | Token approvals, collection approvals |
| 10–12 | Local transactions, next transaction ID, archive references |

Incomplete uploads are temporary. Pending mint reservations are transient and block a normal pre-upgrade save until resolved. Save and restore errors trap the upgrade. The restore path does not silently initialize an empty collection.

### Upgrade rehearsal

1. Build the candidate and an independently reviewed predecessor. Preserve the predecessor Wasm outside this repository.
2. Set `POCKET_IC_BIN` and `PREVIOUS_WASM` to absolute paths, then run `./tests/run.sh`. The optional upgrade test installs the earlier module, creates synthetic state and upgrades it to the candidate.
3. Check ownership, approvals, administrators, whitelist, schedules, history and asset retrieval against an operator-controlled baseline. Review legacy approvals explicitly. The snapshot format does not store the original granting owner on individual token approvals.
4. Rehearse with representative data sizes. Heap clones and full-state serialization can exhaust memory or instruction budgets, especially for media-heavy collections. A small fixture alone cannot establish production capacity.
5. For a separately authorized rollout, pause sales, finish pending transfers and uploads, preserve a restorable snapshot and confirm controller access. Use upgrade mode. Reinstalling discards state. Check the same baseline again before reopening sales.

## Release differences

- The repository contains one deployable Rust package. It has no production deployment map, historical collection data or marketplace application.
- The generated DID exposes the actual handlers, including listing eligibility, assignment, available bundles, schedule removal and HTTP callbacks. Metadata properties use `opt Value`. Chunk status is a query and finalization happens automatically.
- Debug queries and the debug refund name were removed. Use `admin_refund_payment` for an explicitly authorized refund. There is no public `refund_payment` or `finalize_chunk_upload`. Refresh client bindings before use.
- Token transfers clear prior token approvals. Anonymous callers cannot mint, transfer or grant approvals. The last System administrator cannot be demoted. Royalty changes and payouts require System authority.
- Inventory is checked before charging. Pending purchases reserve IDs. Price selection keeps fee and ledger together. Proportional pricing multiplies before integer division. Window flags account for activation, visibility and pricing.
- HTTP streaming reads stored assets on every callback. New direct uploads normalize recognized encoded images. Verify older encoded media separately before rollout.

## Test and interface maintenance

```sh
# Run the standard suite with a local simulator.
export POCKET_IC_BIN=/absolute/path/to/pocket-ic
./tests/run.sh

# Include the predecessor upgrade when the old module is available.
PREVIOUS_WASM=/absolute/path/to/predecessor.wasm ./tests/run.sh
```

The [runner](../tests/run.sh) checks formatting, compares Candid, builds release Wasm and the test ledger, and runs [PocketIC scenarios](../tests/src/lib.rs). Tests cover admin restrictions, free and paid distribution, allowance and transfer failures, overlapping requests, direct and delegated transfer, expiration, HTTP chunk assembly, multi-page streaming and upgrade persistence. The [ledger fixture](../tests/fixtures/mock_ledger.rs) simulates payment responses only. Never deploy it as a real ledger.

After intentionally changing a method or a Candid type, regenerate with `UPDATE_CANDID=1 cargo test --locked --lib`. Review the DID diff and rerun the suite without that environment variable. Pair every new exported method with a permission entry in the [API reference](API.md). Keep both dependency lockfiles under version control.

## Operational limits

- There is no automatic archive rollover, transaction deduplication, burn method, dedicated approval revocation API or certified history. Indexers should persist observed transaction IDs and handle duplicate reads.
- The principal-based account model, custom result shapes and partial consent messages require specific client support. Consent text describes a method without verifying its arguments.
- Logs, ownership and public asset metadata can expose principals, memos and uploader information. Keep sensitive information out of public fields.
- Payouts, refunds and price settings are privileged operations. Verify ledger balances and block heights independently. The test suite uses simulated payments. It does not validate live funds, gateway behavior, dependency security or full standards conformance.
