// Writes Plenty Core's test vectors from today's Node server code (guide §13).
//
//   node tools/make-vectors/node/make.mjs <path to plenty-connect>            write vectors/<folder>/node.json
//   node tools/make-vectors/node/make.mjs <path to plenty-connect> --only atrest   write just that folder
//   node tools/make-vectors/node/make.mjs <path to plenty-connect> --check    check every vector (Node's and
//                                                                             Kotlin's) against today's Node code
//
// Every case is made by calling plenty-connect's own functions, never by re-typing them. Random values (the IV in a
// sealed blob, an ECDSA signature) are recorded as they came out; the IV is part of the blob, so Rust can rebuild the
// exact bytes, and a signature is checked rather than reproduced. Keys are made-up and fixed (vectors/keys.json).
// Nothing personal goes in a vector.

import { readFileSync, writeFileSync, existsSync, mkdirSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';
import { generateKeyPairSync, sign, verify, createPublicKey, createPrivateKey, createHash } from 'node:crypto';

const here = dirname(fileURLToPath(import.meta.url));
const VECTORS = resolve(here, '../../../vectors');
const [connectArg, ...flags] = process.argv.slice(2);
if (!connectArg) {
  console.error('Give the path to a plenty-connect checkout, for example: node tools/make-vectors/node/make.mjs ../plenty-connect');
  process.exit(2);
}
const CONNECT = resolve(connectArg);
const CHECK = flags.includes('--check');
// --only <folder>: write just that folder (the others keep their recorded random values)
const ONLY = flags.includes('--only') ? flags[flags.indexOf('--only') + 1] : null;
const load = (rel) => import(pathToFileURL(join(CONNECT, rel)).href);

const box = await load('src/box.mjs');
const auth = await load('src/auth.mjs');
const store = await load('src/store.mjs');
const { makeErrors, checkErrors } = await import('./errors.mjs');
const shareMod = await import('./share.mjs');
const formats = await import('./formats.mjs');
const backupMod = await import('./backup.mjs');
const atRestMod = await import('./atrest.mjs');

const b64u = (b) => Buffer.from(b).toString('base64url');
const unb64u = (s) => Buffer.from(s, 'base64url');
const commit = (dir) => {
  try {
    return execFileSync('git', ['-C', dir, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  } catch {
    return 'unknown';
  }
};
const readJson = (p) => JSON.parse(readFileSync(p, 'utf8'));
const writeJson = (p, v) => {
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, JSON.stringify(v, null, 2) + '\n');
};

// ---- Fixed, made-up keys (made once, then kept) ----

const KEYS_FILE = join(VECTORS, 'keys.json');
function p256() {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  return { pkcs8: b64u(privateKey.export({ type: 'pkcs8', format: 'der' })), spki: b64u(publicKey.export({ type: 'spki', format: 'der' })) };
}
let keys;
if (existsSync(KEYS_FILE)) keys = readJson(KEYS_FILE);
else if (CHECK) throw new Error('vectors/keys.json is missing');
else {
  const p384 = generateKeyPairSync('ec', { namedCurve: 'secp384r1' }).publicKey.export({ type: 'spki', format: 'der' });
  keys = {
    about: 'Made-up P-256 keys for test vectors only. Never used anywhere real. pkcs8 and spki are DER, base64url.',
    server_box: p256(),
    phone_box: p256(),
    phone_box_2: p256(),
    device: p256(),
    other_device: p256(),
    p384_spki: b64u(p384),
  };
  writeJson(KEYS_FILE, keys);
}

const source = { writer: 'tools/make-vectors/node/make.mjs', plenty_connect: commit(CONNECT), node: process.version };

// ---- box: the encrypted link ----

const BOX_MESSAGES = [
  { name: 'small JSON', plain: '{"hello":true}' },
  { name: 'words and emoji', plain: '{"title":"Arvo footy at the oval 🏉","note":"Bring the esky — and sunscreen."}' },
  { name: 'one byte', plain: 'x' },
  { name: '70 kB JSON', plain: JSON.stringify({ items: Array.from({ length: 2000 }, (_, i) => ({ id: `item_${i}`, n: i })) }) },
];

function boxCase(phone, name) {
  const header = `v1 ${phone.spki}`;
  const k = box.boxKeys(keys.server_box.pkcs8, keys.server_box.spki, box.parseBoxHeader(header));
  return {
    name,
    phone_box_pkcs8: phone.pkcs8,
    phone_box_spki: phone.spki,
    header,
    request_key: b64u(k.req),
    answer_key: b64u(k.res),
    messages: BOX_MESSAGES.map((m) => ({
      name: m.name,
      plain: m.plain,
      request_blob: b64u(box.sealBox(k.req, Buffer.from(m.plain))),
      answer_blob: b64u(box.sealBox(k.res, Buffer.from(m.plain))),
    })),
  };
}

function headerCase(value) {
  try {
    const key = box.parseBoxHeader(value);
    return { header: value, ok: true, phone_key: key };
  } catch (e) {
    return { header: value, ok: false };
  }
}

function makeBox() {
  const k = box.boxKeys(keys.server_box.pkcs8, keys.server_box.spki, keys.phone_box.spki);
  const good = b64u(box.sealBox(k.req, Buffer.from('{"hello":true}')));
  const flip = (s, i) => {
    const b = unb64u(s);
    b[i] ^= 0x01;
    return b64u(b);
  };
  const opens = (blob, key = k.req) => {
    try {
      box.openBox(key, unb64u(blob));
      return true;
    } catch {
      return false;
    }
  };
  const bad = [
    { name: 'IV changed', blob: flip(good, 0) },
    { name: 'tag changed', blob: flip(good, 14) },
    { name: 'ciphertext changed', blob: flip(good, 30) },
    { name: 'too short (27 bytes)', blob: b64u(unb64u(good).subarray(0, 27)) },
    { name: 'empty', blob: '' },
  ].map((c) => ({ ...c, opens: opens(c.blob) }));
  bad.push({ name: 'request blob opened with the answer key', blob: good, key: 'answer', opens: opens(good, k.res) });
  let p384 = 'accepted';
  try {
    box.boxKeys(keys.server_box.pkcs8, keys.server_box.spki, keys.p384_spki);
  } catch {
    p384 = 'refused';
  }
  return {
    about: 'The encrypted link (plenty-connect/src/box.mjs, docs/protocol.md "The encrypted link"). Blobs are iv (12) | tag (16) | ciphertext, AES-256-GCM; keys from ECDH P-256 then HKDF-SHA256 with salt = phone SPKI | server SPKI. All bytes base64url; plain is UTF-8 text.',
    source,
    server_box_pkcs8: keys.server_box.pkcs8,
    server_box_spki: keys.server_box.spki,
    fingerprint: box.fingerprint(keys.server_box.spki),
    info_request: 'plenty-connect-box-v1 request',
    info_answer: 'plenty-connect-box-v1 answer',
    cases: [boxCase(keys.phone_box, 'phone key 1'), boxCase(keys.phone_box_2, 'phone key 2')],
    headers: [
      `v1 ${keys.phone_box.spki}`,
      `  v1 ${keys.phone_box.spki}  `,
      '',
      'v1',
      'v1 ',
      `v2 ${keys.phone_box.spki}`,
      `V1 ${keys.phone_box.spki}`,
      `v1  ${keys.phone_box.spki}`,
      'v1 abc',
      `v1 ${keys.phone_box.spki}+`,
      `v1 ${'A'.repeat(201)}`,
    ].map(headerCase),
    header_missing_means: 'not boxed',
    bad_blobs: bad,
    p384_phone_key: { spki: keys.p384_spki, result: p384 },
  };
}

// ---- signing ----

const DEVICE_ID = 'dev_TestPhone001';
const SIGN_CASES = [
  { name: 'GET, no body, boxed', method: 'GET', path: '/api/v1/hello', t: '1797052555000', n: 'nonceAAAAAAAAAAAAAAAA', body: '', box: 'phone_box' },
  { name: 'POST with a body, boxed', method: 'POST', path: '/api/v1/push', t: '1797052555123', n: 'nonceBBBBBBBBBBBBBBBB', body: '{"records":[{"collection":"todo","id":"t_1","rev":1}]}', box: 'phone_box' },
  { name: 'method in lower case', method: 'post', path: '/api/v1/push', t: '1797052555124', n: 'nonceCCCCCCCCCCCCCCCC', body: '{}', box: 'phone_box' },
  { name: 'path with a query', method: 'GET', path: '/api/v1/pull?since=42&limit=500', t: '1797052555125', n: 'nonceDDDDDDDDDDDDDDDD', body: '', box: 'phone_box' },
  { name: 'path with an encoded space', method: 'GET', path: '/api/v1/files/abc%20def', t: '1797052555126', n: 'nonceEEEEEEEEEEEEEEEE', body: '', box: 'phone_box' },
  { name: 'not boxed', method: 'GET', path: '/api/v1/box', t: '1797052555127', n: 'nonceFFFFFFFFFFFFFFFF', body: '', box: null },
  { name: 'box header with spaces around it', method: 'GET', path: '/api/v1/hello', t: '1797052555128', n: 'nonceGGGGGGGGGGGGGGGG', body: '', box: 'phone_box', boxPad: '  ' },
  { name: 'box header of only spaces', method: 'GET', path: '/api/v1/hello', t: '1797052555129', n: 'nonceHHHHHHHHHHHHHHHH', body: '', boxRaw: '   ' },
  { name: 'streamed upload signs X-Content-SHA256', method: 'PUT', path: '/api/v1/files/upload', t: '1797052555130', n: 'nonceIIIIIIIIIIIIIIII', body: '', bodyHash: 'q1MKE-RZFJgrefm34_uDHlfkzGq5fmjnwmdRpyw43kg', box: 'phone_box' },
  { name: 'UTF-8 body', method: 'POST', path: '/api/v1/push', t: '1797052555131', n: 'nonceJJJJJJJJJJJJJJJJ', body: '{"name":"Zoë’s café ☕"}', box: 'phone_box' },
];

function makeSigning() {
  const priv = createPrivateKey({ key: unb64u(keys.device.pkcs8), format: 'der', type: 'pkcs8' });
  const pub = createPublicKey({ key: unb64u(keys.device.spki), format: 'der', type: 'spki' });
  const other = createPublicKey({ key: unb64u(keys.other_device.spki), format: 'der', type: 'spki' });
  const cases = SIGN_CASES.map((c) => {
    const body = Buffer.from(c.body);
    const boxHeader = c.boxRaw ?? (c.box ? `${c.boxPad ?? ''}v1 ${keys[c.box].spki}${c.boxPad ?? ''}` : null);
    const v1 = auth.signingString(c.method, c.path, c.t, c.n, body, c.bodyHash);
    const v2 = auth.signingStringV2(c.method, c.path, c.t, c.n, body, c.bodyHash, boxHeader);
    const sig = sign('sha256', Buffer.from(v2), priv);
    if (!verify('sha256', Buffer.from(v2), pub, sig)) throw new Error('signature did not check');
    return {
      name: c.name,
      method: c.method,
      path: c.path,
      t: c.t,
      n: c.n,
      body: c.body,
      body_sha256: b64u(store.sha256(body)),
      body_hash: c.bodyHash ?? null,
      box_header: boxHeader,
      signing_v1: v1,
      signing_v2: v2,
      signature_v2: b64u(sig),
      authorization_v2: `PlentyConnect1 d=${DEVICE_ID}, t=${c.t}, n=${c.n}, s=${b64u(sig)}, v=2`,
      checks_with_other_key: verify('sha256', Buffer.from(v2), other, sig),
    };
  });
  const authHeaders = [
    `PlentyConnect1 d=${DEVICE_ID}, t=1797052555000, n=nonceAAAAAAAAAAAAAAAA, s=abc, v=2`,
    `PlentyConnect1 d=${DEVICE_ID},t=1797052555000,n=nonceAAAAAAAAAAAAAAAA,s=abc`,
    `  PlentyConnect1   d=${DEVICE_ID}, s=a=b  `,
    'PlentyConnect2 d=dev_x',
    'Bearer abc',
    '',
    'PlentyConnect1 ',
    'PlentyConnect1 d',
  ].map((h) => ({ header: h, fields: auth.parseAuthorization(h) }));
  return {
    about: 'How phones sign requests (plenty-connect/src/auth.mjs, docs/protocol.md "Signing"). ECDSA P-256 with SHA-256, DER signature, base64url. Signatures are random by design: check them, never expect the same bytes.',
    source,
    device_id: DEVICE_ID,
    device_pkcs8: keys.device.pkcs8,
    device_spki: keys.device.spki,
    other_device_spki: keys.other_device.spki,
    cases,
    authorization_headers: authHeaders,
    rules: {
      clock_skew_ms: 10 * 60 * 1000,
      device_id: '^dev_[A-Za-z0-9_-]{12}$',
      t: '^\\d{10,16}$',
      n: '^[A-Za-z0-9_-]{16,48}$',
    },
  };
}

// ---- check mode: every vector against today's Node code ----

function checkBox(v, label) {
  let n = 0;
  if (box.fingerprint(v.server_box_spki) !== v.fingerprint) throw new Error(`${label}: fingerprint`);
  for (const c of v.cases) {
    const k = box.boxKeys(v.server_box_pkcs8, v.server_box_spki, box.parseBoxHeader(c.header));
    if (b64u(k.req) !== c.request_key || b64u(k.res) !== c.answer_key) throw new Error(`${label}: keys for ${c.name}`);
    for (const m of c.messages) {
      if (box.openBox(k.req, unb64u(m.request_blob)).toString('utf8') !== m.plain) throw new Error(`${label}: request ${m.name}`);
      if (box.openBox(k.res, unb64u(m.answer_blob)).toString('utf8') !== m.plain) throw new Error(`${label}: answer ${m.name}`);
      n += 2;
    }
  }
  for (const h of v.headers ?? []) {
    const got = headerCase(h.header);
    if (got.ok !== h.ok || (h.ok && got.phone_key !== h.phone_key)) throw new Error(`${label}: header ${JSON.stringify(h.header)}`);
    n++;
  }
  return n;
}

function checkSigning(v, label) {
  let n = 0;
  const pub = createPublicKey({ key: unb64u(v.device_spki), format: 'der', type: 'spki' });
  for (const c of v.cases) {
    const body = Buffer.from(c.body);
    if (auth.signingString(c.method, c.path, c.t, c.n, body, c.body_hash ?? undefined) !== c.signing_v1) throw new Error(`${label}: v1 ${c.name}`);
    if (auth.signingStringV2(c.method, c.path, c.t, c.n, body, c.body_hash ?? undefined, c.box_header) !== c.signing_v2) throw new Error(`${label}: v2 ${c.name}`);
    if (!verify('sha256', Buffer.from(c.signing_v2), pub, unb64u(c.signature_v2))) throw new Error(`${label}: signature ${c.name}`);
    n += 3;
  }
  for (const h of v.authorization_headers ?? []) {
    if (JSON.stringify(auth.parseAuthorization(h.header)) !== JSON.stringify(h.fields)) throw new Error(`${label}: header ${JSON.stringify(h.header)}`);
    n++;
  }
  return n;
}

const FOLDERS = {
  box: { make: makeBox, check: checkBox },
  signing: { make: makeSigning, check: checkSigning },
  errors: { make: () => makeErrors(CONNECT, source), check: (v, label) => checkErrors(v, label, CONNECT) },
  share: { make: () => shareMod.makeShare(store, source), check: (v, label) => shareMod.checkShare({ ...v, known_differences: readJson(join(VECTORS, 'share', 'known-differences.json')).cases }, label, store) },
  rights: { serverOnly: true, make: () => shareMod.makeRights(CONNECT, source), check: (v, label) => shareMod.checkRights(v, label, CONNECT) },
  sealing: { phoneOnly: true, check: (v, label) => formats.checkSealing(v, label, join(VECTORS, 'sealing')) },
  'phone-sync': { phoneOnly: true, check: (v, label) => formats.checkPhoneSync(v, label) },
  parcels: { phoneOnly: true, check: (v, label) => formats.checkParcels(v, label, join(VECTORS, 'parcels')) },
  'mail-settings': { phoneOnly: true, check: (v, label) => formats.checkMailSettings(v, label) },
  backup: { serverOnly: true, make: () => backupMod.makeBackup(CONNECT, source), check: (v, label) => backupMod.checkBackup(v, label, CONNECT) },
  ids: { serverOnly: true, make: () => shareMod.makeIds(CONNECT, source), check: (v, label) => shareMod.checkIds(v, label, CONNECT) },
  atrest: { serverOnly: true, make: () => atRestMod.makeAtRest(store, source), check: (v, label) => atRestMod.checkAtRest(v, label, store) },
};

if (CHECK) {
  let total = 0;
  let disagree = 0;
  for (const [folder, f] of Object.entries(FOLDERS)) {
    for (const who of ['node', 'kotlin']) {
      const p = join(VECTORS, folder, `${who}.json`);
      if (!existsSync(p)) {
        if (who === 'kotlin' && f.serverOnly) continue; // rules only the server applies: phones have nothing to compare
        if (who === 'node' && f.phoneOnly) continue; // formats only phones write
        console.log(`${folder}/${who}.json: not there yet`);
        continue;
      }
      try {
        const n = await f.check(readJson(p), `${folder}/${who}.json`);
        console.log(`${folder}/${who}.json: ${n} checks agree with Node`);
        total += n;
      } catch (e) {
        console.log(`${folder}/${who}.json: DISAGREES WITH NODE\n  ${String(e.message).split('\n').join('\n  ')}`);
        disagree++;
      }
    }
  }
  if (disagree) {
    console.log(`${total} checks agree; ${disagree} file(s) disagree with Node (held for Declan: see docs/STATUS.md).`);
    process.exit(1);
  }
  console.log(`All ${total} checks agree.`);
} else {
  for (const [folder, f] of Object.entries(FOLDERS)) {
    if (f.phoneOnly) continue; // only phones write these: Kotlin's files are the vectors, Node checks them
    if (ONLY && folder !== ONLY) continue;
    const v = await f.make();
    writeJson(join(VECTORS, folder, 'node.json'), v);
    console.log(`wrote vectors/${folder}/node.json`);
  }
  // a fresh copy must check, or something is wrong with the writer itself
  for (const [folder, f] of Object.entries(FOLDERS)) if (!f.phoneOnly && (!ONLY || folder === ONLY)) await f.check(readJson(join(VECTORS, folder, 'node.json')), folder);
  console.log('Every new vector checks against Node.');
}
