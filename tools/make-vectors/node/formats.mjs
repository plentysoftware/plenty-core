// An independent reader for the phone-only formats (vectors/sealing, vectors/phone-sync), written only from their
// descriptions, not from the Kotlin code. The Kotlin shared code is the only old code that writes these formats, so
// this is the second opinion: if it opens Kotlin's files and gets the same keys, the formats are what the
// descriptions say, and Rust can be built from them.
//
// The details that matter (all checked below):
//   PLNTYLK1  "PLNTYLK1" | rounds (4, big-endian) | salt (16) | iv (12) | ciphertext | tag (16)  ← tag at the END
//             key = PBKDF2-HMAC-SHA256(password, salt, rounds, 32); AES-256-GCM; AAD = the 40-byte header
//   PLNTYLK2  "PLNTYLK2" | rounds (4) | salt (16) | prefix (7), then 1 MiB pieces, each ciphertext | tag;
//             piece nonce = prefix (7) | piece number (4, big-endian) | 1 if last else 0; AAD = the 35-byte header
//   PLSF      "PLSF" | 1 | 1 | rounds (4) | salt (16) | nonce (12) | ciphertext | tag; AAD = the 26-byte header;
//             the plain text is gzip(JSON). Not locked: "PLSF" | 1 | 0 | gzip(JSON)
//   phone sync: sha256(…) and hmac(key, …) take each part as length (4, big-endian) | part; HKDF-SHA256 for 32
//             bytes, an empty salt meaning 32 zero bytes; frames are AES-256-GCM, iv = 0 (4) | number (8),
//             AAD = "<label>|<number>", tag at the end.

import { createDecipheriv, createHash, createHmac, hkdfSync, pbkdf2Sync, createPrivateKey, createPublicKey, diffieHellman } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const un = (s) => Buffer.from(s, 'base64url');
const b64u = (b) => Buffer.from(b).toString('base64url');
const be32 = (n) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};

/** AES-256-GCM with the tag at the end (Java's way). */
function gcmOpen(key, iv, sealed, aad) {
  const d = createDecipheriv('aes-256-gcm', key, iv);
  if (aad) d.setAAD(aad);
  d.setAuthTag(sealed.subarray(sealed.length - 16));
  return Buffer.concat([d.update(sealed.subarray(0, sealed.length - 16)), d.final()]);
}

export function openLocked(file, password) {
  const magic = file.subarray(0, 8).toString('latin1');
  const rounds = file.readUInt32BE(8);
  const salt = file.subarray(12, 28);
  const key = pbkdf2Sync(password, salt, rounds, 32, 'sha256');
  if (magic === 'PLNTYLK1') {
    const header = file.subarray(0, 40);
    return gcmOpen(key, file.subarray(28, 40), file.subarray(40), header);
  }
  if (magic !== 'PLNTYLK2') throw new Error('not a locked file');
  const header = file.subarray(0, 35);
  const prefix = file.subarray(28, 35);
  const out = [];
  const PIECE = 1 << 20;
  let at = 35;
  for (let i = 0; at < file.length; i++) {
    const take = Math.min(PIECE + 16, file.length - at);
    const last = at + take >= file.length;
    const nonce = Buffer.concat([prefix, be32(i), Buffer.from([last ? 1 : 0])]);
    out.push(gcmOpen(key, nonce, file.subarray(at, at + take), header));
    at += take;
  }
  return Buffer.concat(out);
}

export const bytesFrom = (n, start) => Buffer.from(Array.from({ length: n }, (_, i) => (i + start) % 251));

export function checkSealing(v, label, folder) {
  let n = 0;
  for (const f of v.locked_files) {
    const file = f.file_path ? readFileSync(join(folder, f.file_path)) : un(f.file);
    const plain = openLocked(file, f.password);
    const want = f.plain !== undefined ? un(f.plain) : bytesFrom(1_200_000, 7);
    if (!plain.equals(want)) throw new Error(`${label}: ${f.name} didn't open to the same bytes`);
    if (f.format !== file.subarray(0, 8).toString('latin1')) throw new Error(`${label}: ${f.name} format`);
    n++;
  }
  for (const k of v.password_keys) {
    if (b64u(pbkdf2Sync(k.password, un(k.salt), k.rounds, 32, 'sha256')) !== k.key) throw new Error(`${label}: password key, ${k.rounds} rounds`);
    n++;
  }
  const ff = v.folder_file;
  const locked = un(ff.locked_file);
  if (locked.subarray(0, 6).toString('latin1') !== 'PLSF\x01\x01' || locked.readUInt32BE(6) !== ff.rounds || b64u(locked.subarray(10, 26)) !== ff.salt) throw new Error(`${label}: folder file header`);
  const key = pbkdf2Sync(ff.password, un(ff.salt), ff.rounds, 32, 'sha256');
  if (b64u(key) !== ff.key) throw new Error(`${label}: folder file key`);
  const sealed = locked.subarray(26);
  const json1 = JSON.parse(gunzipSync(gcmOpen(key, sealed.subarray(0, 12), sealed.subarray(12), locked.subarray(0, 26))).toString('utf8'));
  const plainFile = un(ff.plain_file);
  if (plainFile.subarray(0, 6).toString('latin1') !== 'PLSF\x01\x00') throw new Error(`${label}: plain folder file header`);
  const json2 = JSON.parse(gunzipSync(plainFile.subarray(6)).toString('utf8'));
  if (JSON.stringify(json1) !== JSON.stringify(ff.json) || JSON.stringify(json2) !== JSON.stringify(ff.json)) throw new Error(`${label}: folder file JSON`);
  n += 3;
  return n;
}

const parts = (...ps) => Buffer.concat(ps.flatMap((p) => [be32(p.length), p]));
const sha = (...ps) => createHash('sha256').update(parts(...ps)).digest();
const mac = (key, ...ps) => createHmac('sha256', key).update(parts(...ps)).digest();
const hkdf = (ikm, salt, info) => Buffer.from(hkdfSync('sha256', ikm, salt.length ? salt : Buffer.alloc(32), Buffer.from(info), 32));
const priv = (pkcs8) => createPrivateKey({ key: un(pkcs8), format: 'der', type: 'pkcs8' });
const pub = (spki) => createPublicKey({ key: un(spki), format: 'der', type: 'spki' });

export function checkPhoneSync(v, label) {
  let n = 0;
  const eq = (what, got, want) => {
    if (got !== want) throw new Error(`${label}: ${what}: Node's reading ${got}, Kotlin ${want}`);
    n++;
  };
  const secret = un(v.pairing_secret);
  const app = Buffer.from(v.app);
  const shower = un(v.shower_spki);
  const scanner = un(v.scanner_spki);
  const ecdh = diffieHellman({ privateKey: priv(v.scanner_pkcs8), publicKey: pub(v.shower_spki) });
  eq('ecdh', b64u(ecdh), v.ecdh_secret);
  const th = sha(Buffer.from('plenty-pair-v1'), app, shower, scanner, secret);
  eq('transcript', b64u(th), v.transcript);
  eq('proof', b64u(mac(secret, Buffer.from('plenty-pair-v1'), app, shower, scanner, Buffer.from(v.proof_scanner_id), Buffer.from(v.proof_scanner_name))), v.proof);
  const root = hkdf(ecdh, th, 'plenty-pair-v1 root');
  eq('root', b64u(root), v.root);
  const c = hkdf(root, th, 'plenty-pair-v1 code');
  eq('short code', String(c.readUInt32BE(0) % 1_000_000).padStart(6, '0'), v.short_code);
  eq('pair key (shower)', b64u(hkdf(root, th, 'plenty-pair-v1 shower')), v.pair_key_shower);
  eq('pair key (scanner)', b64u(hkdf(root, th, 'plenty-pair-v1 scanner')), v.pair_key_scanner);
  const appKey = hkdf(root, Buffer.alloc(0), `plenty-sync-v1 app:${v.app}`);
  eq('app key', b64u(appKey), v.app_key);
  eq('pair id', b64u(hkdf(root, Buffer.alloc(0), 'plenty-pair-v1 id')).slice(0, 16), v.pair_id);
  eq('discovery name', 'p' + mac(appKey, Buffer.from('nsd'), Buffer.from(String(v.discovery_day)), Buffer.from(v.discovery_phone)).subarray(0, 6).toString('hex'), v.discovery_name);
  eq('hint', b64u(mac(appKey, Buffer.from('hint'), un(v.hint_nonce)).subarray(0, 16)), v.hint);
  const s = v.session;
  const dh = diffieHellman({ privateKey: priv(s.dh_device_pkcs8), publicKey: pub(s.dh_other_spki) });
  eq('round secret', b64u(dh), s.dh);
  const sth = sha(Buffer.from('plenty-sync-v1'), un(s.hello1), un(s.nonce_r), un(s.eph_r));
  eq('round transcript', b64u(sth), s.transcript);
  const ikm = Buffer.concat([appKey, dh]);
  const keys = { i2r: hkdf(ikm, sth, 'plenty-sync-v1 i2r'), r2i: hkdf(ikm, sth, 'plenty-sync-v1 r2i') };
  eq('i2r', b64u(keys.i2r), s.i2r);
  eq('r2i', b64u(keys.r2i), s.r2i);
  eq('mac i', b64u(hkdf(ikm, sth, 'plenty-sync-v1 mac i')), s.mac_i);
  eq('mac r', b64u(hkdf(ikm, sth, 'plenty-sync-v1 mac r')), s.mac_r);
  const frameKeys = { ...keys, 'pair-s': hkdf(root, th, 'plenty-pair-v1 shower'), 'pair-c': hkdf(root, th, 'plenty-pair-v1 scanner') };
  for (const [lab, frames] of Object.entries(v.frames)) {
    frames.forEach((f, i) => {
      const iv = Buffer.concat([Buffer.alloc(4), Buffer.alloc(4), be32(i)]);
      eq(`frame ${lab} ${i}`, gcmOpen(frameKeys[lab], iv, un(f.sealed), Buffer.from(`${lab}|${i}`)).toString('utf8'), f.plain);
    });
  }
  return n;
}

// ---- Plenty Files parcels and Plenty Mail's settings backup (written by the apps' own code) ----

/** iv (12) | ciphertext | tag (16), as Parcel.kt seals. */
const openIvFirst = (key, blob, aad) => gcmOpen(key, blob.subarray(0, 12), blob.subarray(12), aad);

export function checkParcels(v, label, folder) {
  let n = 0;
  const fileKey = un(v.file_key);
  for (const w of v.wrapped) {
    const b = un(w.wrapped);
    const len = b.readUInt16BE(0);
    const eph = b.subarray(2, 2 + len);
    const secret = diffieHellman({ privateKey: priv(w.inbox_pkcs8), publicKey: pub(b64u(eph)) });
    const k = Buffer.from(hkdfSync('sha256', secret, Buffer.concat([eph, un(w.inbox_spki)]), Buffer.from('plenty-parcel-v1 key'), 32));
    if (!openIvFirst(k, b.subarray(2 + len), Buffer.from('key')).equals(fileKey)) throw new Error(`${label}: wrapped key`);
    n++;
  }
  for (const nm of v.names) {
    // the sealed name opens to exactly what was sealed; opens_as is that name made safe (checked by safe_names' rule)
    if (openIvFirst(fileKey, un(nm.sealed), Buffer.from('name')).toString('utf8') !== nm.name) throw new Error(`${label}: name ${nm.name}`);
    n++;
  }
  for (const body of v.bodies) {
    const sealed = readFileSync(join(folder, body.file_path));
    if (createHash('sha256').update(sealed).digest('base64url') !== body.sha256) throw new Error(`${label}: sha256 of ${body.size}`);
    if (sealed.length !== body.sealed_size || sealed.subarray(0, 4).toString('latin1') !== 'PLP1') throw new Error(`${label}: size or magic of ${body.size}`);
    const parts = [];
    let at = 4;
    for (let i = 0; at < sealed.length; i++) {
      const len = sealed.readUInt32BE(at);
      const piece = sealed.subarray(at + 4, at + 4 + len);
      at += 4 + len;
      const last = at >= sealed.length;
      const aad = Buffer.alloc(9);
      aad.writeBigUInt64BE(BigInt(i));
      aad[8] = last ? 1 : 0;
      parts.push(openIvFirst(fileKey, piece, aad));
    }
    const start = Number(/start (\d+)/.exec(body.plain_is)[1]);
    if (!Buffer.concat(parts).equals(bytesFrom(body.size, start))) throw new Error(`${label}: body of ${body.size}`);
    n++;
  }
  return n;
}

export function checkMailSettings(v, label) {
  const r = v.record;
  const key = pbkdf2Sync(v.passphrase, un(r.salt), r.iter, 32, 'sha256');
  if (b64u(key) !== v.key) throw new Error(`${label}: key`);
  const header = (rec) => Buffer.from(`plenty-mail-backup\n${rec.v}\n${rec.at}\n${rec.device}\n${rec.accounts}\n${rec.salt}\n${rec.iter}`);
  const plain = gunzipSync(gcmOpen(key, un(r.iv), un(r.box), header(r))).toString('utf8');
  if (plain !== v.payload) throw new Error(`${label}: payload`);
  let swappedOpens = true;
  try {
    gcmOpen(key, un(r.iv), un(v.swapped_device_record.box), header(v.swapped_device_record));
  } catch {
    swappedOpens = false;
  }
  if (swappedOpens !== v.swapped_device_opens) throw new Error(`${label}: a changed header opened`);
  return 3;
}
