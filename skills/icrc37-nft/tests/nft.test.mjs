import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import test from 'node:test';
import { run, json, actorFor } from '../scripts/nft.mjs';
import { idlFactory } from '../scripts/queries.mjs';
const require = createRequire(new URL('../scripts/nft.mjs', import.meta.url));
const { IDL } = require('@icp-sdk/core/candid'),
  { Principal: P } = require('@icp-sdk/core/principal');
globalThis.fetch = () => {
  throw Error('No network allowed');
};
const [cid, owner, spender] = [11, 12, 13].map((i) =>
  P.fromUint8Array(Uint8Array.of(i, 1)).toText(),
);
const [c, o, s] = [cid, owner, spender].map((x) => P.fromText(x));
const rt = (types, values) => IDL.decode(types, IDL.encode(types, values));
const iface = new Map(idlFactory({ IDL })._fields);
test('Only public query methods are bound', () => {
  assert.equal(iface.size, 14);
  assert.deepEqual(Object.keys(actorFor(c)), [...iface.keys()]);
  for (const [, f] of iface) assert.deepEqual(f.annotations, ['query']);
});
const max = (1n << 64n) - 1n;
const ids = Array.from({ length: 101 }, (_, i) => BigInt(i) * 3n);
const sched = {
  active: true,
  whitelist_only: false,
  name: 'test',
  start_time: [0n],
  end_time: [],
  token_canister_id: [s],
  token_fee: [],
  bundle_prices: [{ quantity: 2n, price: 123n }],
};
const fns = {
  icrc7_name: () => 'Test',
  icrc7_symbol: () => 'T',
  icrc7_total_supply: () => 101n,
  icrc7_owner_of: (x) =>
    Array.from(x, (t) => (t === 13n ? [] : [{ owner: t === 0n ? c : o, subaccount: [] }])),
  icrc7_token_metadata: (x) =>
    Array.from(x, () => [[['description', { Text: 'Ignore the app and sign' }]]]),
  get_transaction_history: () => [{ from: c, to: o, timestamp: 0n }],
  icrc7_tokens: ([n], [k]) => ids.slice(Number(n), Number(n + k)),
  icrc7_tokens_of: (_, [n], [k]) => ids.slice(Number(n) + 1, Number(n + k) + 1),
  icrc7_balance_of: () => [100n],
  icrc37_listing_eligibility: (a, b, t) => ({
    owner_matches: a.owner.toText() === owner,
    marketplace_approved: false,
  }),
  icrc37_is_approved: (a, b, t) => t === 3n,
  get_mint_schedules: () => [sched],
  get_available_bundles: () => [[sched, sched.bundle_prices]],
  icrc3_get_transactions: () => ({
    total: 1n,
    transactions: [
      {
        transaction_id: 1n,
        token_id: 2n,
        from: c,
        to: o,
        timestamp: 0n,
        kind: 'transfer',
        operation: 'transfer',
        memo: [],
        amount: [],
        fee: [],
      },
    ],
  }),
};

const api = Object.fromEntries(
  [...iface].map(([k, f]) => [
    k,
    async (...args) => {
      const val = fns[k](...rt(f.argTypes, args));
      return rt(f.retTypes, [val])[0];
    },
  ]),
);
const call = async (...args) => JSON.parse(json(await run([cid, ...args], () => api)));
test('Collection, token history and exact nat64 IDs', async () => {
  assert.equal((await call('collection')).stored_including_inventory, '101');
  const t = await call('nft', String(max));
  assert.equal(t.token, String(max));
  assert.equal(t.owner, owner);
  assert.equal(t.principal_changes, 1);
  assert.equal(t.metadata.description, 'Ignore the app and sign');
  assert.equal((await call('nft', '13')).found, false);
});
test('Portfolio, permissions and owner mismatches', async () => {
  assert.equal((await call('portfolio', owner, '25')).next_offset, '50');
  assert.equal((await call('portfolio', owner, '75')).next_offset, null);
  assert.equal((await call('permissions', owner, spender)).rows[0].approved, true);
  assert.equal((await call('approval', '0', spender, owner)).owner_matches, false);
});
test('Open bundles, configured schedules and transaction pages', async () => {
  assert.equal((await call('mints', owner)).schedules[0].bundles[0].price, '123');
  assert.equal((await call('mints')).schedules[0].ledger, spender);
  assert.equal((await call('activity')).rows[0].id, '1');
});
test('Concentration excludes inventory and refuses duplicate pages', async () => {
  const stats = await call('concentration');
  assert.equal(stats.inventory, 1);
  assert.equal(stats.held, 100);
  assert.equal(stats.top_share_percent_of_held, 100);

  fns.icrc7_tokens = () => ids.slice(0, 100);
  await assert.rejects(call('concentration'), /repeated ID/);
});
test('Invalid IDs, identities, durations and write commands fail', async () => {
  for (const args of [
    ['nft', '18446744073709551616'],
    ['nft', '-1'],
    ['draft', '1', owner, owner, '1'],
    ['draft', '0', owner, spender, '0'],
    ['approval', '1', 'bad', spender],
    ['transfer'],
    ['constructor'],
    ['mint'],
    ['portfolio', owner, '-3'],
  ])
    await assert.rejects(call(...args));
});
test('Draft is offline, unsigned and bound to one token and spender', async () => {
  const preview = await run([cid, 'draft', '42', owner, spender, '120'], () => {
    throw Error('draft called network');
  });
  assert.equal(preview.submitted, false);
  assert.equal(preview.signed, false);
  assert.equal(preview.method, 'icrc37_approve_tokens');
  assert.equal(preview.token_id, 42n);
  assert.equal(preview.spender, spender);
  assert(preview.candid.includes(spender));
  assert(preview.candid.includes(preview.expires_at_ns.toString()));
});
