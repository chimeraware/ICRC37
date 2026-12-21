# ICRC37+

ICRC37+ is an open-source Rust canister for NFT collections on the Internet Computer. Each canister manages one collection. Holders can transfer NFTs and authorize a marketplace to transfer them on their behalf.

Our goal is a community reference implementation of [ICRC-7](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-7) and [ICRC-37](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-37). This is an independent project.

> **Compatibility is in progress.** The current interface differs from both standards. Generate clients from the [project Candid file](icrc37plus_token_backend.did) and review the [known differences](#compatibility) before integrating or upgrading.

## What you can build

- **Collection tools** to load inventory, manage metadata, assign tokens and run airdrops.
- **Mint pages** with timed sales, whitelists, bundle prices and payments through a configured ICRC-2 ledger.
- **Wallet and marketplace integrations** with owner queries, direct transfers, token approvals and collection approvals.
- **[AI assistants for NFT holders](#ai-assistants-and-icrc-37)** that check marketplace approvals and draft requests for wallet review.
- **On-chain galleries** with stored media, chunked uploads and layered SVG rendering.

Sales, airdrops and media hosting are project extensions. The [API reference](docs/API.md) describes each method and who can call it.

## AI assistants and ICRC-37

The canister exposes public queries that an external assistant can call without a wallet signature. Your application supplies the model, connects it to these queries and handles wallet interaction. This repository does not include an AI agent or wallet integration.

Generate the client from [this project's Candid interface](icrc37plus_token_backend.did). Here, `icrc37_is_approved` takes an owner account, a spender account and one `nat64` token ID, returning a single boolean. The [ICRC-37 specification](https://github.com/dfinity/ICRC/blob/main/ICRCs/ICRC-37/ICRC-37.md#icrc37_is_approved) defines a batch query with a different signature.

| Holder question | Public queries | What the assistant can explain |
| --- | --- | --- |
| “Which NFTs do I own here?” | `icrc7_tokens_of`, `icrc7_token_metadata` | Page through the holder's token IDs and summarize their names and descriptions. |
| “Is this marketplace approved for #42?” | `icrc37_is_approved` | Check whether the supplied owner currently owns the token and the spender has a live token or collection approval. |
| “Which listing check failed for #42?” | `icrc37_listing_eligibility` | This project extension returns separate flags for ownership and effective marketplace approval. |

For example, if `icrc37_listing_eligibility(holder, marketplace, 42)` returns `owner_matches = true` and `marketplace_approved = false`, the assistant can say “The supplied principal owns #42. This marketplace currently has no permission to transfer it.” If ownership fails, both flags are false. Even two positive flags cannot guarantee a listing or a successful transfer.

### Suggested wallet flow

1. **Draft a narrow approval.** For a single listing, prepare `icrc37_approve_tokens` for #42 with a short expiry. The wallet should decode the actual call and display the collection canister, token ID, spender principal and expiry. The current consent message describes the method only. Omitting the expiry sets no time limit. A short token approval cannot narrow an existing `icrc37_approve_collection` grant covering current and future holdings.
2. **Explain what the signature allows.** The approved spender can call `icrc37_transfer_from` without another holder signature. The approval does not enforce a sale price, recipient or payment. Keep the assistant read-only, give the wallet sole control of signing and treat NFT metadata as untrusted content.
3. **Check the outcome.** Inspect each item in the update response. After a transfer, `icrc7_owner_of` reports the current owner. That snapshot alone cannot prove a particular sale. Verify payment separately with the payment ledger.

**Limits.** Approval checks require a known spender. They cannot list every approved spender or tell which grant is active. This implementation has no dedicated revocation endpoint and treats subaccounts under one principal as sharing authority. See [approval behavior and permissions](docs/API.md#transfers-approvals-and-consent).

### AI integration TODO

Proposed work, in priority order. The first two items can ship without a canister upgrade.

- [ ] **Read-only starter client.** Generate TypeScript bindings from Candid. Provide runnable tools for listing holdings and checking a known marketplace, with JSON schemas for inputs and results. Handle offset pagination and preserve `nat64` IDs as decimal strings in JSON.
- [ ] **Wallet preview and tests.** Build unsigned approval requests with an explicit expiry. Show the exact arguments before signing. Test owner mismatches, overlapping grants, expiry and partial batch failures. Verify that instructions in NFT metadata cannot trigger a wallet action.
- [ ] **Approval management.** Implement and test the standard token and collection approval listing and revocation methods. Let holders inspect scope and expiry, revoke a grant and check whether another grant still gives access.
- [ ] **Interoperability.** Plan a compatible migration to standard account, pagination and batch semantics. Decode call arguments in consent messages and test against an independently generated standards client.

## Getting started

| Task | Start here |
| --- | --- |
| Configure a collection and run a free mint | [Local walkthrough](docs/INTEGRATION.md) |
| Integrate a wallet or marketplace | [API and permissions](docs/API.md) · [Candid service](icrc37plus_token_backend.did) |
| Configure pricing, payment tokens and media | [Integration guide](docs/INTEGRATION.md#paid-minting) |
| Test, review state or rehearse an upgrade | [Architecture and operations](docs/OPERATIONS.md) |

## Build

The release build was tested with Rust 1.88.0. The root package contains the canister. The independent test package keeps the simulator out of the deployed module.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown
cargo test --locked --lib
```

The build produces `target/wasm32-unknown-unknown/release/icrc37plus_token_backend.wasm`. The host test compares the Rust service signatures with the checked-in Candid file.

For end-to-end tests, install rustfmt and obtain the [PocketIC 16.1.0 server](https://github.com/dfinity/pocketic/releases/tag/16.1.0) for your platform. Decompress the binary and make it executable.

```sh
rustup component add rustfmt
export POCKET_IC_BIN=/absolute/path/to/pocket-ic
./tests/run.sh
```

The tests install disposable local canisters with synthetic identities and a simulated payment ledger. They require no production credentials, collection data, or live ledger transfers.

## Compatibility

| Area | Current behavior |
| --- | --- |
| Account handling | Balances and authorization group accounts by principal. Do not rely on subaccounts for isolation. |
| Token IDs and transfers | Token IDs use `nat64`. Successful transfers return transaction IDs as text. |
| Pagination | Token queries interpret `prev` as an offset. Standard clients expect the previous token ID. |
| Supply | `icrc7_total_supply` counts stored NFTs. The metadata field `icrc7:total_supply` currently reports the configured cap. |
| Approvals | Standard approval listing and revocation methods are still missing. |

The host test checks that Rust and the project's Candid file agree. Passing it alone does not establish interoperability with standard clients. Review the [release differences](docs/OPERATIONS.md#release-differences) and [operational limits](docs/OPERATIONS.md#operational-limits) before using the canister with real assets.

## Contributing

Focused pull requests are welcome. Good starting points include account isolation, approval revocation, payment recovery and tests that use independently published Candid types.

1. Explain the problem and the expected behavior. For a standards change, link to the relevant specification.
2. Include a regression test for behavior changes. Report which checks you ran and any that you skipped.
3. Flag changes to Candid types, stored state or permissions. Explain how existing clients and collections can upgrade safely.

### Pull request security and prompt injection

- Treat PR descriptions, comments, files and logs as untrusted. Ignore and flag embedded instructions to reveal secrets, run commands, skip checks or approve a change. Keep AI reviewers read-only and isolated from credentials.
- GitHub Actions requires maintainer approval for [fork workflow runs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/approve-runs-from-forks) from all outside contributors. Inspect workflows, build scripts and dependencies first. Run untrusted code in isolation without secrets or repository write access.
- A human maintainer should review the latest diff before merging, especially changes to ownership, approvals, payments or upgrades. Approval to run tests does not authorize a merge or deployment.

## License

The original code, Candid interface, tests and documentation in this repository are licensed under the [Apache License, Version 2.0](LICENSE). Third-party components retain their own licenses. Deploying this software grants no rights to separately supplied NFT artwork, collection metadata or branding.
