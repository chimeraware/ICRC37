# ICRC37

A Rust canister for one NFT collection on the Internet Computer. Load an inventory of tokens, distribute it through timed sales or airdrops, and let holders authorize a marketplace to transfer their NFTs. The canister also stores media, renders layered SVGs, and records local transactions.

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

This implementation exposes ICRC-7 and ICRC-37 style operations, transaction queries and consent messages. Use the supplied Candid types for client generation. Token IDs are `nat64`, transfer successes contain text IDs, pagination uses offsets, and authorization groups accounts by principal. The advertised standards list is a discovery hint. Full standards conformance and production security have not been independently verified.

Read the [release differences and limitations](docs/OPERATIONS.md#release-differences) before integrating an existing client or planning an upgrade.
