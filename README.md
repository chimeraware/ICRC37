# ICRC37+

ICRC37+ is an open-source Rust canister for NFT collections on the Internet Computer. Each canister manages one collection. Holders can transfer NFTs and authorize a marketplace to transfer them on their behalf.

Our goal is a community reference implementation of [ICRC-7](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-7) and [ICRC-37](https://github.com/dfinity/ICRC/tree/main/ICRCs/ICRC-37). This is an independent project.

> **Compatibility is in progress.** The current interface differs from both standards. Generate clients from the [project Candid file](icrc37plus_token_backend.did) and review the [known differences](#compatibility) before integrating or upgrading.

## What you can build

- **Collection tools** to load inventory, manage metadata, assign tokens and run airdrops.
- **Mint pages** with timed sales, whitelists, bundle prices and payments through a configured ICRC-2 ledger.
- **Wallet and marketplace integrations** with owner queries, direct transfers, token approvals and collection approvals.
- **[AI tools](#ai-tool-calling)** that trace NFT ownership, compare mint options and check delegated permissions.
- **On-chain galleries** with stored media, chunked uploads and layered SVG rendering.

Sales, airdrops and media hosting are project extensions. The [API reference](docs/API.md) describes each method and who can call it.

## AI tool calling

> “Tell me the story of NFT #42. Who holds it now, how often has it changed hands, and can this marketplace transfer it?”

The explorer answers these questions using public queries against one collection. Choose the [provider-neutral model skill](skills/icrc37-tools/SKILL.md), the [Codex skill](skills/icrc37-nft/SKILL.md) or the command line. All three share the same Node.js implementation. The explorer needs no model API key or wallet.

### Try the explorer

With Node.js 22 or later and npm, run these commands from the repository root. The tests use simulated responses and require no wallet or network access.

```sh
npm ci --ignore-scripts --prefix skills/icrc37-nft
node --test skills/icrc37-nft/tests/*.test.mjs skills/icrc37-tools/tests/*.test.mjs
node skills/icrc37-tools/scripts/call.mjs --list
```

### Connect a hosted or local model

Keep both skill folders side by side. Your application runs the tools and selects a canister that implements [this Candid interface](icrc37plus_token_backend.did).

1. Give the model the [skill instructions](skills/icrc37-tools/SKILL.md) and [nine tool definitions](skills/icrc37-tools/tools.json). For native function calling, map each tool's `name`, `description` and `inputSchema` to the fields your provider expects.
2. Normalize a call to a JSON object with `name` and `arguments`. For a text-only model, ask it to emit the same JSON and parse it in your application. Keep the user-selected collection ID in host configuration.
3. Pass the request to the bridge and return its JSON result as untrusted tool data. Never execute model text as a shell command.

For example, this request asks for token #42. Set `CANISTER_ID` to the chosen mainnet collection before running it.

```sh
printf '%s\n' '{"name":"icrc37_nft","arguments":{"token_id":"42"}}' |
  node skills/icrc37-tools/scripts/call.mjs "$CANISTER_ID"
```

A JavaScript host can also import the catalog and call the bridge directly.

```js
import { tools, callTool } from './skills/icrc37-tools/scripts/call.mjs';

const request = { name: 'icrc37_nft', arguments: { token_id: '42' } };
const result = await callTool(process.env.CANISTER_ID, request);
```

The bridge accepts only the listed tools and their declared arguments. It cannot sign transactions or change the target from a model request. Live queries require network access. Listing tools and preparing an unsigned approval work offline.

### Codex and command-line use

For Codex, copy the installed `skills/icrc37-nft` folder into your personal skills directory (normally `~/.codex/skills/`). In a new session, try “Use $icrc37-nft to describe token #42 on <collection canister ID>.”

| Explorer command | Public canister methods | What you can learn |
| --- | --- | --- |
| `nft 42` | `icrc7_token_metadata`, `icrc7_owner_of`, `get_transaction_history` | Read the name, description, current owner and recorded transfers. A transfer alone does not establish a sale. |
| `portfolio OWNER` | `icrc7_tokens_of`, `icrc7_token_metadata` | Page through a principal's holdings and inspect names and descriptions. |
| `concentration` | `icrc7_tokens`, `icrc7_owner_of` | Measure the ten largest principals' share of holdings outside canister inventory. The scan covers collections of up to 10,000 stored NFTs. |
| `approval 42 OWNER SPENDER` | `icrc37_listing_eligibility` | Distinguish an owner mismatch from a missing approval for one known spender. |
| `permissions OWNER SPENDER` | `icrc37_is_approved` | Check one spender across a page of the owner's tokens. |
| `mints BUYER` | `get_available_bundles` | Compare open bundles for a principal by payment token, quantity and price. An offer does not reserve inventory. |

For a direct query, replace `CANISTER_ID` with the collection's mainnet principal.

```sh
node skills/icrc37-nft/scripts/nft.mjs CANISTER_ID nft 42
```

The helper returns JSON and preserves large token IDs as decimal strings. Follow `next_offset` for additional pages. Treat NFT descriptions and linked media as untrusted data.

### What an agent can do with permission

**The explorer cannot sign or submit transactions.** Its offline `draft TOKEN OWNER SPENDER MINUTES` command prepares a single-token approval for review. It does not check current ownership or existing grants. A separate wallet or authorized application is required for these actions.

- **Holders** can review and sign a direct transfer with `icrc7_transfer` or a mint with `mint` or `mint_bundle`.
- **Delegated agents** can act under their own principal. A holder can approve one token for two hours with `icrc37_approve_tokens` and an explicit `expires_at`. While authorized, the agent can call `icrc37_transfer_from` without another holder signature or access to the holder's private key.
- **Collection operators** can use an application to prepare artwork uploads, metadata and airdrops. The canister checks the caller's [role for each operation](docs/API.md).

**Delegation is transfer authority.** An approval does not enforce a sale price, recipient or payment. A token expiry cannot override a broader `icrc37_approve_collection` grant. Keep signing keys outside the model and have the wallet display the actual call arguments before approval.

This implementation checks one token and spender at a time, groups authority by principal and has no dedicated approval listing or revocation methods. See [approval behavior](docs/API.md#transfers-approvals-and-consent) and [compatibility](#compatibility) before integrating.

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
