import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { idlFactory } from './queries.mjs';
const require = createRequire(import.meta.url);
const { HttpAgent, AnonymousIdentity, Actor } = require('@icp-sdk/core/agent');
const { Principal } = require('@icp-sdk/core/principal');

const usage = `node nft.mjs CANISTER COMMAND ARGS
  collection
  nft TOKEN [HISTORY_OFFSET]
  portfolio OWNER [OFFSET]
  approval TOKEN OWNER SPENDER
  permissions OWNER SPENDER [OFFSET]
  mints [BUYER]
  activity [OFFSET]
  concentration
  draft TOKEN OWNER SPENDER MINUTES   (offline, unsigned)`;
const fail = (msg) => {
  throw Error(msg);
};
const principal = (text) => {
  const p = Principal.fromText(text);
  if (text !== p.toText() || !p.toUint8Array().length || p.isAnonymous())
    fail('Expected a canonical, non-anonymous principal');
  return p;
};
const account = (x) => ({ owner: principal(x), subaccount: [] });
const num = (x, max = 2n ** 64n - 1n) => {
  if (!/^(0|[1-9][0-9]{0,19})$/.test(x) || BigInt(x) > max)
    fail('Invalid or out-of-range unsigned integer');
  return BigInt(x);
};
const offset = (x) => num(x ?? '0', 4294967295n);
const metadata = (opt) =>
  Object.fromEntries(
    (opt[0] ?? [])
      .filter(
        ([k, v]) => ['name', 'description', 'image'].includes(k) && typeof v.Text === 'string',
      )
      .map(([k, v]) => [k, v.Text.slice(0, 1000)]),
  );
const next = (start, count, total) =>
  count && start + BigInt(count) < total ? start + BigInt(count) : null;
const time = (ns) => new Date(Number(ns / 1000000n)).toISOString();

export function actorFor(id) {
  const agent = HttpAgent.createSync({
    host: 'https://icp-api.io',
    identity: new AnonymousIdentity(),
    verifyQuerySignatures: true,
    retryTimes: 1,
    fetch: (input, init) =>
      fetch(input, { ...init, redirect: 'error', signal: AbortSignal.timeout(20000) }),
  });
  return Actor.createActor(idlFactory, { agent, canisterId: id });
}
export async function run([cid, cmd, ...a], connect = actorFor) {
  const id = principal(cid);
  const syntax = new Map(
    Object.entries({
      collection: [0, 0],
      nft: [1, 2],
      portfolio: [1, 2],
      approval: [3, 3],
      permissions: [2, 3],
      mints: [0, 1],
      activity: [0, 1],
      concentration: [0, 0],
      draft: [4, 4],
    }),
  );
  const range = syntax.get(cmd);
  if (!range || a.length < range[0] || a.length > range[1]) fail(usage);
  const result = (data) => ({ canister: cid, command: cmd, ...data });
  if (cmd === 'draft') {
    const token = num(a[0]),
      owner = principal(a[1]),
      spender = principal(a[2]),
      minutes = num(a[3], 1440n);
    if (!minutes || owner.toText() === spender.toText())
      fail('Use a distinct spender and 1–1440 minutes for this preview');
    const expiry = BigInt(Date.now()) * 1000000n + minutes * 60000000000n;
    return result({
      offline: true,
      signed: false,
      submitted: false,
      expected_caller: a[1],
      expires_utc: time(expiry),
      method: 'icrc37_approve_tokens',
      token_id: token,
      spender: a[2],
      expires_at_ns: expiry,
      candid:
        '(vec { record { token_id = ' +
        token +
        ' : nat64; spender = record { owner = principal "' +
        a[2] +
        '"; subaccount = null }; expires_at = opt (' +
        expiry +
        ' : nat64); memo = null; created_at_time = null; from_subaccount = null } })',
      warning:
        'Ownership and existing grants were not checked. This permits transfer to any recipient without proving payment. Other approvals may outlast this one.',
    });
  }
  const api = connect(id);
  if (cmd === 'collection') {
    const [name, symbol, stored] = await Promise.all([
      api.icrc7_name(),
      api.icrc7_symbol(),
      api.icrc7_total_supply(),
    ]);
    return result({ name, symbol, stored_including_inventory: stored });
  }
  if (cmd === 'nft') {
    const token = num(a[0]),
      start = offset(a[1]);
    const [owner] = await api.icrc7_owner_of([token]);
    if (!owner.length) return result({ token, found: false });
    const [[meta], history] = await Promise.all([
      api.icrc7_token_metadata([token]),
      api.get_transaction_history(token),
    ]);
    return result({
      token,
      found: true,
      owner: owner[0].owner.toText(),
      metadata: metadata(meta),
      recorded_transfers: history.length,
      principal_changes: history.filter((h) => h.from.toText() !== h.to.toText()).length,
      history: history
        .slice(Number(start), Number(start) + 25)
        .map((h) => ({ from: h.from.toText(), to: h.to.toText(), utc: time(h.timestamp) })),
      next_offset: next(start, 25, BigInt(history.length)),
    });
  }
  if (cmd === 'approval') {
    const flags = await api.icrc37_listing_eligibility(account(a[1]), account(a[2]), num(a[0]));
    return result({ token: a[0], owner: a[1], spender: a[2], ...flags });
  }
  if (cmd === 'portfolio' || cmd === 'permissions') {
    const check = cmd === 'permissions',
      holder = account(a[0]),
      spender = check ? account(a[1]) : null;
    const start = offset(a[check ? 2 : 1]),
      count = check ? 10n : 25n;
    const [[total], ids] = await Promise.all([
      api.icrc7_balance_of([holder]),
      api.icrc7_tokens_of(holder, [start], [count]),
    ]);
    if (!ids.length && start < total)
      fail('No progress in portfolio page. Check the interface or refresh the balance.');
    const rows = [];
    if (check) {
      for (const token of ids)
        rows.push({ token, approved: await api.icrc37_is_approved(holder, spender, token) });
    } else if (ids.length) {
      const data = await api.icrc7_token_metadata(ids);
      if (data.length !== ids.length) fail('Incomplete metadata page');
      ids.forEach((token, i) => rows.push({ token, metadata: metadata(data[i]) }));
    }
    return result({
      owner: a[0],
      spender: check ? a[1] : undefined,
      total,
      offset: start,
      rows,
      next_offset: next(start, ids.length, total),
    });
  }
  if (cmd === 'mints') {
    const rows = a.length
      ? (await api.get_available_bundles(principal(a[0]))).map(([s, b]) => ({
          ...s,
          bundle_prices: b,
        }))
      : await api.get_mint_schedules();
    return result({
      buyer: a[0],
      mode: a.length ? 'open_for_buyer' : 'configured_including_inactive',
      schedules: rows.map((s) => ({
        name: s.name,
        active: s.active,
        whitelist_only: s.whitelist_only,
        starts: s.start_time.map(time)[0] ?? null,
        ends: s.end_time.map(time)[0] ?? null,
        ledger: s.token_canister_id[0]?.toText() ?? null,
        token_fee: s.token_fee[0] ?? null,
        bundles: s.bundle_prices,
      })),
    });
  }
  if (cmd === 'activity') {
    const start = offset(a[0]),
      { total, transactions } = await api.icrc3_get_transactions({ start: [start], length: [25] });
    return result({
      total,
      offset: start,
      rows: transactions.map((t) => ({
        id: t.transaction_id,
        token: t.token_id,
        kind: t.kind,
        operation: t.operation.slice(0, 250),
        utc: time(t.timestamp),
        from: t.from.toText(),
        to: t.to.toText(),
      })),
      next_offset: next(start, transactions.length, total),
    });
  }
  if (cmd !== 'concentration') fail(usage);
  const supply = await api.icrc7_total_supply();
  if (supply > 10000n) fail('This helper limits full scans to 10,000 stored tokens.');
  const balances = new Map(),
    seen = new Set();
  let inventory = 0;
  while (BigInt(seen.size) < supply) {
    const ids = await api.icrc7_tokens([BigInt(seen.size)], [100n]);
    if (!ids.length || ids.length > 100) fail('Invalid token page');
    const owners = await api.icrc7_owner_of(ids);
    if (owners.length !== ids.length) fail('Incomplete ownership results');
    ids.forEach((token, i) => {
      const who = owners[i][0]?.owner.toText();
      if (!who || seen.has(token)) fail('Missing owner or repeated ID. No aggregate reported.');
      seen.add(token);
      if (who === cid) inventory++;
      else balances.set(who, (balances.get(who) ?? 0) + 1);
    });
  }
  if (BigInt(seen.size) !== supply || (await api.icrc7_total_supply()) !== supply)
    fail('Supply changed during scan');
  const held = seen.size - inventory;
  const top = [...balances.entries()]
    .sort((x, y) => y[1] - x[1] || x[0].localeCompare(y[0]))
    .slice(0, 10);
  const topTokens = top.reduce((sum, [, n]) => sum + n, 0);
  return result({
    stored: supply,
    inventory,
    held,
    holder_principals: balances.size,
    top,
    top_tokens: topTokens,
    top_share_percent_of_held: held ? Number(((100 * topTokens) / held).toFixed(4)) : null,
    atomic_snapshot: false,
  });
}
export const json = (obj) =>
  JSON.stringify(obj, (_, v) => (typeof v === 'bigint' ? String(v) : v), 2);
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  if (!args.length || args[0] === '--help') console.log(usage);
  else {
    const timeout = setTimeout(() => {
      console.error('Stopped after 120 seconds. No complete result.');
      process.exit(1);
    }, 120000);
    try {
      console.log(json(await run(args)));
    } catch (e) {
      console.error(json({ error: String(e.message).slice(0, 450) }));
      process.exitCode = 1;
    } finally {
      clearTimeout(timeout);
    }
  }
}
