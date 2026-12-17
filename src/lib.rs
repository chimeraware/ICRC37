//! Single-collection NFT canister. See docs/API.md for the wire contract.
use candid::{CandidType, Deserialize, Nat, Principal};
use ic_cdk::api::{caller, time};
use ic_cdk_macros::*;
use serde::Serialize;
use std::{cell::RefCell, collections::HashMap};
mod admin;
mod assets;
mod history;
mod ledger;
mod lifecycle;
mod mint;
mod payments;
use admin::{is_admin, is_system_admin, is_whitelisted};
use history::record_transaction;
#[derive(CandidType, Deserialize, Clone, Debug, Serialize)]
pub struct AssetMetadata {
    pub key: String,
    pub content_type: String,
    pub size: u64,
    pub created_at: u64,
    pub modified_at: u64,
    pub description: Option<String>,
    pub uploaded_by: Principal,
}

// Define admin types
#[derive(Clone, Debug, CandidType, Deserialize, Serialize, PartialEq)]
enum AdminType {
    System,     // Can do everything, including adding/removing admins
    Functional, // Manages collection settings, assets, schedules and access lists
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct Admin {
    owner: Principal,
    admin_type: AdminType,
}

// Define mint schedule with start/end time and associated prices
#[derive(CandidType, Deserialize, Serialize, Clone, Debug)]
pub struct MintSchedule {
    pub name: String, // Descriptive name for the schedule (e.g. "Standard", "Whitelist", "Early Bird")
    pub bundle_prices: Vec<BundlePrice>, // Bundle prices directly associated with this schedule
    pub start_time: Option<u64>, // Start time in nanoseconds since epoch (None = no start restriction)
    pub end_time: Option<u64>,   // End time in nanoseconds since epoch (None = no end restriction)
    pub active: bool,            // Whether this schedule is currently active
    pub whitelist_only: bool,    // Whether this schedule is only for whitelisted users
    pub token_canister_id: Option<Principal>, // Canister ID of the token to use for payment (None = default ICP)
    pub token_fee: Option<Nat>, // Fee for the token transfers (None = use default token fee)
}

// Collection metadata and configuration
#[derive(CandidType, Deserialize, Serialize, Clone, Debug)]
pub struct CollectionDetails {
    // Required Fields
    pub name: String,        // icrc7:name
    pub symbol: String,      // icrc7:symbol
    pub description: String, // icrc7:description

    // Optional Standard Fields
    pub supply_cap: Option<u64>,          // icrc7:supply_cap
    pub external_url: String,             // icrc7:external_url
    pub image: Option<String>,            // icrc7:image
    pub background_color: Option<String>, // icrc7:background_color

    // Royalty Information
    pub royalties: Option<u16>, // icrc7:royalties (in basis points, e.g., 500 = 5%)
    pub royalty_recipient: Option<Principal>, // icrc7:royalty_recipient

    // Extended Metadata Fields
    pub banner_image: Option<String>,    // icrc7:banner_image
    pub featured_image: Option<String>,  // icrc7:featured_image
    pub collection_info: Option<String>, // icrc7:collection (JSON string with additional collection info)

    // Pricing
    pub pricing_enabled: bool,
    // Schedules collection instead of individual time fields
    pub mint_schedules: Vec<MintSchedule>,
}

// In-memory storage using thread_local
thread_local! {

    static NFTS: RefCell<HashMap<u64, NFT>> = RefCell::new(HashMap::new());
    static OWNER_TOKENS: RefCell<HashMap<Principal, Vec<u64>>> = RefCell::new(HashMap::new());
    static WHITELIST: RefCell<HashMap<Principal, bool>> = RefCell::new(HashMap::new());
    static ADMINS: RefCell<HashMap<Principal, AdminType>> = RefCell::new(HashMap::new());
    static COLLECTION_DETAILS: RefCell<CollectionDetails> = RefCell::new(CollectionDetails {
        // Required Fields
        name: "ICRC-37+ NFT".to_string(),
        symbol: "ICRC37+".to_string(),
        description: "NFT collection with delegated transfers".to_string(),

        // Optional Standard Fields
        supply_cap: Some(1000),
        external_url: String::new(),
        image: None,
        background_color: None,

        // Royalty Information
        royalties: Some(500), // 5% royalty (500 basis points)
        royalty_recipient: None,

        // Extended Metadata Fields
        banner_image: None,
        featured_image: None,
        collection_info: None,
        mint_schedules: vec![
            MintSchedule {
                name: "Standard".to_string(),
                bundle_prices: Vec::new(),
                start_time: None,
                end_time: None,
                active: false,
                whitelist_only: false,
                token_canister_id: None, // Default to ICP
                token_fee: None, // Default to standard fee
            },
            MintSchedule {
                name: "Whitelist".to_string(),
                bundle_prices: Vec::new(),
                start_time: None,
                end_time: None,
                active: false,
                whitelist_only: true,
                token_canister_id: None, // Default to ICP
                token_fee: None, // Default to standard fee
            },
        ],
        pricing_enabled: false,
    });
    static ASSETS: RefCell<HashMap<String, Asset>> = RefCell::new(HashMap::new());
    // Retain the legacy minted-assets slot for stable memory compatibility.
    static MINTED_ASSETS: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
    // ICRC-37 Approvals storage
    static TOKEN_APPROVALS: RefCell<HashMap<u64, HashMap<Principal, ApprovalInfo>>> = RefCell::new(HashMap::new());
    static COLLECTION_APPROVALS: RefCell<HashMap<Principal, HashMap<Principal, ApprovalInfo>>> = RefCell::new(HashMap::new());
    // ICRC-3 Transaction log storage
    static TRANSACTIONS: RefCell<Vec<Transaction>> = RefCell::new(Vec::new());
    static TRANSACTION_ID_COUNTER: RefCell<u64> = RefCell::new(0);
    static ARCHIVES: RefCell<Vec<ArchiveInfo>> = RefCell::new(Vec::new());
}

// Define ICRC-37 compatible NFT type
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct NFT {
    token_id: u64,
    owner: Account,
    metadata: NFTMetadata,
    created_at: u64,
    transfer_history: Vec<TransferRecord>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct NFTMetadata {
    name: String,
    description: String,
    image_url: String,
    content_url: Option<String>,
    content_type: Option<String>,
    properties: Option<Value>,
    is_layered: bool,
    svg_id: Option<u64>,
    layers: Option<Vec<String>>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct TransferRecord {
    from: Principal,
    to: Principal,
    timestamp: u64,
}

// Define ICRC-7/37 compatible types
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct Account {
    owner: Principal,
    subaccount: Option<Vec<u8>>, // Changed from [u8; 32] to Vec<u8> for easier serialization
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ListingEligibility {
    owner_matches: bool,
    marketplace_approved: bool,
}

#[derive(Clone, Debug, CandidType, Deserialize)]
struct TransferArg {
    from_subaccount: Option<Vec<u8>>, // Changed from [u8; 32] to Vec<u8>
    to: Account,
    token_id: u64,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

// TransferResult type to match the DID file definition
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
enum TransferResult {
    Ok(String),
    Err(TransferError),
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
enum TransferError {
    BadFee { expected_fee: Nat },
    BadBurn { min_burn_amount: Nat },
    InsufficientFunds { balance: Nat },
    TooOld,
    CreatedInFuture { ledger_time: u64 },
    Duplicate { duplicate_of: u64 },
    GenericError { error_code: Nat, message: String },
    TemporarilyUnavailable,
    Unauthorized,
    NotFound,
}

// ICRC-3 data structures for transaction logs
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct Transaction {
    kind: String,
    timestamp: u64,
    token_id: u64,
    from: Principal,
    to: Principal,
    amount: Option<Nat>,
    fee: Option<Nat>,
    memo: Option<Vec<u8>>,
    operation: String, // Additional details about the operation
    transaction_id: u64,
}

// Initialization data for canister deployment
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct InitializationData {
    transactions: Option<Vec<Transaction>>,
    nfts: Option<Vec<NFTInitializationData>>,
    collection_details: Option<CollectionDetails>,
    nft_metadata: Option<Vec<NFTMetadataInitializationData>>,
}

// NFT metadata for initialization
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct NFTMetadataInitializationData {
    token_id: u64,
    metadata: NFTMetadata,
}

// NFT data for initialization
#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct NFTInitializationData {
    token_id: u64,
    nft: NFT,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct GetTransactionsRequest {
    start: Option<u64>,  // Start index (inclusive)
    length: Option<u16>, // Maximum number of transactions to return
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct GetTransactionsResponse {
    transactions: Vec<Transaction>,
    total: u64, // Total number of transactions available
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ArchiveInfo {
    canister_id: Principal,
    start: u64, // First transaction index in this archive
    end: u64,   // Last transaction index in this archive (inclusive)
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ApprovalInfo {
    spender: Principal,
    token_id: u64,
    expires_at: Option<u64>,
    created_at: u64,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ApprovalArgs {
    from_subaccount: Option<Vec<u8>>,
    spender: Account,
    token_id: u64,
    expires_at: Option<u64>,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ApprovalCollectionArgs {
    from_subaccount: Option<Vec<u8>>,
    spender: Account,
    expires_at: Option<u64>,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct TransferFromArgs {
    spender_subaccount: Option<Vec<u8>>,
    from: Account,
    to: Account,
    token_id: u64,
    memo: Option<Vec<u8>>,
    created_at_time: Option<u64>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct Standard {
    name: String,
    url: String,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
enum Value {
    Nat(Nat),
    Int(i64),
    Text(String),
    Blob(Vec<u8>),
}

#[derive(CandidType, Deserialize, Serialize, Clone, Debug)]
struct UpdateCollectionDetailsArgs {
    // Basic Fields
    name: Option<String>,
    symbol: Option<String>,
    description: Option<String>,
    supply_cap: Option<u64>,
    external_url: Option<String>,
    image: Option<String>,
    background_color: Option<String>,

    // Royalty Information
    royalties: Option<u16>,
    royalty_recipient: Option<Principal>,

    // Extended Metadata Fields
    banner_image: Option<String>,
    featured_image: Option<String>,
    collection_info: Option<String>,

    // Pricing
    pricing_enabled: Option<bool>,
    mint_schedules: Option<Vec<MintSchedule>>,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize, PartialEq, Eq, Ord, PartialOrd)]
pub struct BundlePrice {
    pub quantity: u64, // Number of NFTs in the bundle
    pub price: Nat,    // Price in ledger base units
}

const MAX_QUERY_BATCH_SIZE: u16 = 100;
const MAX_UPDATE_BATCH_SIZE: u16 = 20;
const DEFAULT_TAKE_VALUE: u64 = 10;
const MAX_TAKE_VALUE: u64 = 100;

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct ConsentMessageMetadata {
    pub language: String,
    pub utc_offset_minutes: Option<i16>,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct ConsentMessageSpec {
    pub metadata: ConsentMessageMetadata,
    pub device_spec: Option<String>,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct ConsentMessageRequest {
    pub arg: Vec<u8>,
    pub method: String,
    pub user_preferences: ConsentMessageSpec,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct FieldsDisplay {
    pub intent: String,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub enum ConsentMessage {
    GenericDisplayMessage(String),
    FieldsDisplayMessage(FieldsDisplay),
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct ConsentInfo {
    pub consent_message: ConsentMessage,
    pub metadata: ConsentMessageMetadata,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub struct ErrorInfo {
    pub description: String,
}

#[derive(Debug, Clone, CandidType, Deserialize)]
pub enum Icrc21Error {
    UnsupportedCanisterCall(ErrorInfo),
    ConsentMessageUnavailable(ErrorInfo),
    InsufficientPayment(ErrorInfo),
    GenericError {
        error_code: Nat,
        description: String,
    },
}

// Arguments for updating a specific mint schedule
#[derive(CandidType, Deserialize, Clone, Debug)]
pub struct UpdateMintScheduleArgs {
    pub name: String, // Name of the schedule to update (must be unique)
    pub bundle_prices: Vec<BundlePrice>, // Bundle prices directly associated with this schedule
    pub start_time: Option<u64>, // Start time in nanoseconds since epoch
    pub end_time: Option<u64>, // End time in nanoseconds since epoch
    pub active: Option<bool>, // Whether this schedule is active
    pub whitelist_only: Option<bool>, // Whether this schedule is only for whitelisted users
    pub token_canister_id: Option<Principal>, // Canister ID of the token to use for payment (None = default ICP)
    pub token_fee: Option<Nat>, // Fee for the token transfers (None = use default token fee)
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct Asset {
    key: String,
    content_type: String,
    data: Vec<u8>,
    description: Option<String>,
    uploaded_by: Principal,
    created_at: u64,
    modified_at: u64,
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct UploadArgs {
    key: Option<String>,         // Optional, will be generated if not provided
    content_type: String,        // MIME type (e.g., "image/png")
    data: Vec<u8>,               // Binary content
    description: Option<String>, // Optional description stored in metadata
}

// Chunk upload related structures

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ChunkUploadInit {
    key: Option<String>,         // Optional, will be generated if not provided
    content_type: String,        // MIME type (e.g., "image/png")
    description: Option<String>, // Optional description stored in metadata
    chunk_size: usize,           // Size of each chunk in bytes
    total_size: usize,           // Total size of the file in bytes
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ChunkUploadState {
    key: String,                 // The asset key
    content_type: String,        // MIME type
    description: Option<String>, // Optional description
    chunk_size: usize,           // Size of each chunk
    total_size: usize,           // Total expected size
    chunks_received: Vec<bool>,  // Which chunks have been received
    data: Vec<Vec<u8>>,          // The accumulated chunks
    created_at: u64,             // When the upload was initiated
    modified_at: u64,            // Last modified time
    uploaded_by: Principal,      // Who initiated the upload
    complete: bool,              // Whether all chunks have been received
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ChunkData {
    key: String,        // The asset key for the upload
    chunk_index: usize, // Index of this chunk (0-based)
    data: Vec<u8>,      // The chunk data
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct ChunkUploadStatus {
    key: String,            // The asset key
    total_chunks: usize,    // Total number of chunks expected
    chunks_received: usize, // Number of chunks received so far
    complete: bool,         // Whether all chunks have been received
}

#[derive(Clone, Debug, CandidType, Deserialize)]
struct HttpRequest {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    certificate_version: Option<u16>,
}

#[derive(Clone, Debug, CandidType)]
struct HttpResponse {
    status_code: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    streaming_strategy: Option<StreamingStrategy>,
}

#[derive(Clone, Debug, CandidType)]
enum StreamingStrategy {
    Callback {
        callback: StreamingCallback,
        token: StreamingCallbackToken,
    },
}

#[derive(Clone, Debug, CandidType, Deserialize, Serialize)]
struct StreamingCallbackToken {
    key: String,
    content_encoding: String,
    index: usize,
    sha256: Option<Vec<u8>>,
}

#[derive(Clone, Debug, CandidType, Serialize)]
struct StreamingCallbackHttpResponse {
    body: Vec<u8>,
    token: Option<StreamingCallbackToken>,
}

#[derive(CandidType, Deserialize, Serialize, Debug)]
pub struct SystemInfo {
    pub cycles: u64,
    pub memory_size: u64,
    pub heap_size: u64,
    pub timestamp: u64,
    pub canister_id: Principal,
    pub status: String,
}

#[cfg_attr(test, candid::candid_method(query))]
#[query]
pub fn get_system_info() -> SystemInfo {
    SystemInfo {
        cycles: ic_cdk::api::canister_balance(),
        memory_size: ic_cdk::api::stable::stable_size() as u64,
        heap_size: 0, // heap_size not available in ic_cdk::api
        timestamp: ic_cdk::api::time(),
        canister_id: ic_cdk::api::id(),
        status: "Running".to_string(),
    }
}

// Get all NFT holders and their owned tokens
#[cfg_attr(test, candid::candid_method(query))]
#[query]
fn get_all_holders_and_nfts() -> HashMap<Principal, Vec<u64>> {
    OWNER_TOKENS.with(|owner_tokens| owner_tokens.borrow().clone())
}

#[derive(Clone, Debug)]
struct StreamingCallback;

impl CandidType for StreamingCallback {
    fn _ty() -> candid::types::Type {
        candid::types::Type::Func(candid::types::Function {
            modes: vec![candid::parser::types::FuncMode::Query],
            args: vec![StreamingCallbackToken::ty()],
            rets: vec![StreamingCallbackHttpResponse::ty()],
        })
    }
    fn idl_serialize<S: candid::types::Serializer>(&self, serializer: S) -> Result<(), S::Error> {
        serializer.serialize_function(ic_cdk::id().as_slice(), "http_request_streaming_callback")
    }
}

#[cfg(test)]
candid::export_service!();

#[test]
fn candid_interface_matches_rust() {
    let service = __export_service();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/icrc37plus_token_backend.did");
    if std::env::var_os("UPDATE_CANDID").is_some() {
        std::fs::write(path, format!("{service}\n")).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path).unwrap().trim(),
        service.trim()
    );
}
