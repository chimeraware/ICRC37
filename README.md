# ICRC37+

ICRC37+ is an open-source Rust canister for NFT collections on the Internet Computer. Each canister manages one collection. Holders can transfer NFTs and authorize a marketplace to transfer them on their behalf.

Our goal is a community reference implementation of [ICRC-7](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-7) and [ICRC-37](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-37). This is an independent project.

> **Compatibility is in progress.** The current interface differs from both standards. Generate clients from the [project Candid file](icrc37plus_token_backend.did) and review the [known differences](#compatibility) before integrating or upgrading.

## What you can build

- **Collection tools** to load inventory, manage metadata, assign tokens and run airdrops.
- **Mint pages** with timed sales, whitelists, bundle prices and payments through a configured ICRC-2 ledger.
- **Wallet and marketplace integrations** with owner queries, direct transfers, token approvals and collection approvals.
- **On-chain galleries** with stored media, chunked uploads and layered SVG rendering.

Sales, airdrops and media hosting are project extensions. The [API reference](docs/API.md) describes each method and who can call it.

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
