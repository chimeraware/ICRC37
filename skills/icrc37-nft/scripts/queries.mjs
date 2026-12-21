export const idlFactory = ({ IDL }) => {
  const BundlePrice = IDL.Record({ 'quantity' : IDL.Nat64, 'price' : IDL.Nat });
  const MintSchedule = IDL.Record({
    'active' : IDL.Bool,
    'name' : IDL.Text,
    'end_time' : IDL.Opt(IDL.Nat64),
    'token_canister_id' : IDL.Opt(IDL.Principal),
    'start_time' : IDL.Opt(IDL.Nat64),
    'whitelist_only' : IDL.Bool,
    'token_fee' : IDL.Opt(IDL.Nat),
    'bundle_prices' : IDL.Vec(BundlePrice),
  });
  const TransferRecord = IDL.Record({
    'to' : IDL.Principal,
    'from' : IDL.Principal,
    'timestamp' : IDL.Nat64,
  });
  const Account = IDL.Record({
    'owner' : IDL.Principal,
    'subaccount' : IDL.Opt(IDL.Vec(IDL.Nat8)),
  });
  const ListingEligibility = IDL.Record({
    'marketplace_approved' : IDL.Bool,
    'owner_matches' : IDL.Bool,
  });
  const GetTransactionsRequest = IDL.Record({
    'start' : IDL.Opt(IDL.Nat64),
    'length' : IDL.Opt(IDL.Nat16),
  });
  const Transaction = IDL.Record({
    'to' : IDL.Principal,
    'fee' : IDL.Opt(IDL.Nat),
    'transaction_id' : IDL.Nat64,
    'token_id' : IDL.Nat64,
    'from' : IDL.Principal,
    'kind' : IDL.Text,
    'memo' : IDL.Opt(IDL.Vec(IDL.Nat8)),
    'operation' : IDL.Text,
    'timestamp' : IDL.Nat64,
    'amount' : IDL.Opt(IDL.Nat),
  });
  const GetTransactionsResponse = IDL.Record({
    'total' : IDL.Nat64,
    'transactions' : IDL.Vec(Transaction),
  });
  const Value = IDL.Variant({
    'Int' : IDL.Int64,
    'Nat' : IDL.Nat,
    'Blob' : IDL.Vec(IDL.Nat8),
    'Text' : IDL.Text,
  });
  return IDL.Service({
    'get_available_bundles' : IDL.Func(
        [IDL.Principal],
        [IDL.Vec(IDL.Tuple(MintSchedule, IDL.Vec(BundlePrice)))],
        ['query'],
      ),
    'get_mint_schedules' : IDL.Func([], [IDL.Vec(MintSchedule)], ['query']),
    'get_transaction_history' : IDL.Func(
        [IDL.Nat64],
        [IDL.Vec(TransferRecord)],
        ['query'],
      ),
    'icrc37_is_approved' : IDL.Func(
        [Account, Account, IDL.Nat64],
        [IDL.Bool],
        ['query'],
      ),
    'icrc37_listing_eligibility' : IDL.Func(
        [Account, Account, IDL.Nat64],
        [ListingEligibility],
        ['query'],
      ),
    'icrc3_get_transactions' : IDL.Func(
        [GetTransactionsRequest],
        [GetTransactionsResponse],
        ['query'],
      ),
    'icrc7_balance_of' : IDL.Func(
        [IDL.Vec(Account)],
        [IDL.Vec(IDL.Nat64)],
        ['query'],
      ),
    'icrc7_name' : IDL.Func([], [IDL.Text], ['query']),
    'icrc7_owner_of' : IDL.Func(
        [IDL.Vec(IDL.Nat64)],
        [IDL.Vec(IDL.Opt(Account))],
        ['query'],
      ),
    'icrc7_symbol' : IDL.Func([], [IDL.Text], ['query']),
    'icrc7_token_metadata' : IDL.Func(
        [IDL.Vec(IDL.Nat64)],
        [IDL.Vec(IDL.Opt(IDL.Vec(IDL.Tuple(IDL.Text, Value))))],
        ['query'],
      ),
    'icrc7_tokens' : IDL.Func(
        [IDL.Opt(IDL.Nat64), IDL.Opt(IDL.Nat64)],
        [IDL.Vec(IDL.Nat64)],
        ['query'],
      ),
    'icrc7_tokens_of' : IDL.Func(
        [Account, IDL.Opt(IDL.Nat64), IDL.Opt(IDL.Nat64)],
        [IDL.Vec(IDL.Nat64)],
        ['query'],
      ),
    'icrc7_total_supply' : IDL.Func([], [IDL.Nat64], ['query']),
  });
};
export const init = ({ IDL }) => { return []; };
