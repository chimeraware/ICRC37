import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { run, json } from '../../icrc37-nft/scripts/nft.mjs';

const catalog = JSON.parse(readFileSync(new URL('../tools.json', import.meta.url), 'utf8'));
export const tools = structuredClone(catalog);

// Explicit positional order for the shared CLI. JSON property order is irrelevant.
const commands = new Map([
  ['icrc37_collection', ['collection']],
  ['icrc37_nft', ['nft', 'token_id', 'offset']],
  ['icrc37_portfolio', ['portfolio', 'owner', 'offset']],
  ['icrc37_approval', ['approval', 'token_id', 'owner', 'spender']],
  ['icrc37_permissions', ['permissions', 'owner', 'spender', 'offset']],
  ['icrc37_mints', ['mints', 'buyer']],
  ['icrc37_activity', ['activity', 'offset']],
  ['icrc37_concentration', ['concentration']],
  ['icrc37_draft', ['draft', 'token_id', 'owner', 'spender', 'minutes']],
]);

function isObject(value) {
  return (
    value !== null && typeof value === 'object' && Object.getPrototypeOf(value) === Object.prototype
  );
}

// Pass the collection separately from trusted host configuration. Only the
// request comes from the model. The optional connector is for offline tests.
export async function callTool(canister, request, connect) {
  if (typeof canister !== 'string' || !canister || canister.length > 63)
    throw new Error('A collection canister principal is required');
  if (
    !isObject(request) ||
    !Object.hasOwn(request, 'name') ||
    !Object.hasOwn(request, 'arguments') ||
    Object.keys(request).length !== 2
  )
    throw new Error('Expected only name and arguments');
  const { name, arguments: args } = request;
  const spec = catalog.find((t) => t.name === name);
  if (!spec || !commands.has(name)) throw new Error('Unknown NFT tool');
  if (!isObject(args)) throw new Error('Expected an arguments object');
  const { properties, required } = spec.inputSchema;
  for (const key of required) {
    if (!Object.hasOwn(args, key)) throw new Error('Missing argument: ' + key);
  }
  for (const [key, value] of Object.entries(args)) {
    if (!Object.hasOwn(properties, key)) throw new Error('Unexpected argument');
    if (
      typeof value !== 'string' ||
      value.length > 63 ||
      !new RegExp(properties[key].pattern).test(value)
    )
      throw new Error('Invalid argument: ' + key);
  }
  const [cmd, ...keys] = commands.get(name);
  const values = keys.filter((k) => Object.hasOwn(args, k)).map((k) => args[k]);
  return JSON.parse(json(await run([canister, cmd, ...values], connect)));
}

async function readRequest() {
  const chunks = [];
  let bytes = 0;
  for await (const chunk of process.stdin) {
    bytes += chunk.length;
    if (bytes > 8192) throw new Error('Input exceeds 8192 bytes');
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString('utf8'));
  } catch {
    throw new Error('Expected one JSON request on stdin');
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [target, ...extra] = process.argv.slice(2);
  const limit = setTimeout(() => {
    console.error(JSON.stringify({ error: 'Timed out waiting for a complete result' }));
    process.exit(1);
  }, 120000);
  try {
    if (!target || extra.length)
      throw new Error('Usage: node scripts/call.mjs CANISTER_ID | --list');
    const output = target === '--list' ? tools : await callTool(target, await readRequest());
    console.log(JSON.stringify(output));
  } catch (error) {
    console.error(JSON.stringify({ error: String(error.message).slice(0, 450) }));
    process.exitCode = 1;
  } finally {
    clearTimeout(limit);
  }
}
