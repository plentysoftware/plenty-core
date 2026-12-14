// The server's sealing at rest (plenty-connect/src/store.mjs seal, open, sealText, openText and meta): what the data
// key seals in plenty.db and the data folder, each blob tied to where it belongs by a label (AES-256-GCM's AAD).
// Made with the server's own functions; the key is made-up and fixed (derived from a phrase, so it never changes).

import { createHash } from 'node:crypto';

const b64u = (b) => Buffer.from(b).toString('base64url');
const unb64u = (s) => Buffer.from(s, 'base64url');
const KEY = createHash('sha256').update('plenty-core vectors: the data key at rest (made up)').digest();

// one of every kind of label the server uses (DATA.md, "Sealing")
const CASES = [
  ['a record', 'notes/n_abc.1', '{"title":"Shopping","text":"milk"}'],
  ['a household record', 'calendars/household.cal1', '{"name":"Family","color":"#123456"}'],
  ['a person\'s name', 'person-name', 'Alice'],
  ['a phone\'s name', 'device-name', 'Pixel 9a'],
  ['a phone\'s address', 'device-ip', '192.168.1.50'],
  ['the audit log', 'log', '{"by":"per_x","what":"joined"}'],
  ['a phone backup\'s name', 'backup-name', 'Notes backup'],
  ['a phone backup', 'phone-backup/bak_AAAAAAAAAAAA', 'PK backup bytes'],
  ['a file', 'file/' + 'A'.repeat(43), 'file bytes'],
  ['a file\'s piece', `file/${'B'.repeat(43)}/3`, 'piece bytes'],
  ['a link\'s token', 'feed-token', 'tok_abcdefghijklmnopqrstuv'],
  ['a parcel\'s keys', 'parcel-keys/pcl_AAAAAAAAAAAAAAAA', '{"dev_x":"d3JhcHBlZA"}'],
  ['a parcel\'s name', 'parcel-name/pcl_AAAAAAAAAAAAAAAA', 'U0VBTEVE'],
  ['now playing', 'nowplaying/per_x/install-1', '{"items":[]}'],
  ['Home Assistant\'s token', 'ha-token', 'long-lived-token'],
  ['a Jellyfin server\'s key', 'jf-key/jf_AAAAAAAA', 'jellyfin-key'],
  ['empty', 'notes/n_empty', ''],
  ['not ASCII', 'person-name', 'Zoë 🌏 Ångström'],
];

export function makeAtRest(store, source) {
  const cases = CASES.map(([about, label, plain]) => ({ about, label, plain, blob: b64u(store.seal(KEY, Buffer.from(plain), label)) }));
  const text = [['Alice', 'person-name'], ['Pixel 9a', 'device-name'], ['{"x":1}', 'log']].map(([plain, label]) => ({ label, plain, column: store.sealText(KEY, plain, label) }));
  // meta: { "$sealed": base64url(seal(JSON, "meta/<k>")) }; "rev" is plain
  const meta = [['house', { name: 'Home', addresses: { home: '192.168.1.20:8787' } }], ['maps', { regions: {}, preferServer: true }]].map(([k, v]) => ({
    k, value: v, column: JSON.stringify({ $sealed: b64u(store.seal(KEY, Buffer.from(JSON.stringify(v)), `meta/${k}`)) }),
  }));
  return {
    about: 'The server\'s sealing at rest (plenty-connect/src/store.mjs; plenty-connect server/docs/DATA.md "Sealing"): AES-256-GCM under the data key, iv (12) | tag (16) | ciphertext, the label as AAD. A column holds sealed text as "s1:" + base64url(blob); a meta value as {"$sealed": base64url(blob)} with label "meta/<k>". The same blob with another label, or another key, must not open.',
    source,
    data_key: b64u(KEY),
    cases,
    text,
    meta,
    plain_text: [{ column: 'Alice', reads_as: 'Alice', about: 'no "s1:": read as it is (a server from before 0.20.0)' }],
  };
}

export function checkAtRest(v, label, store) {
  const key = unb64u(v.data_key);
  let n = 0;
  for (const c of v.cases) {
    if (store.open(key, unb64u(c.blob), c.label).toString('utf8') !== c.plain) throw new Error(`${label}: ${c.about} doesn't open to its plain text`);
    let opened = true;
    try {
      store.open(key, unb64u(c.blob), `${c.label}x`);
    } catch {
      opened = false;
    }
    if (opened) throw new Error(`${label}: ${c.about} opened with the wrong label`);
    n += 2;
  }
  for (const t of v.text) {
    if (!t.column.startsWith('s1:') || store.openText(key, t.column, t.label) !== t.plain) throw new Error(`${label}: sealed text for ${t.label}`);
    n++;
  }
  for (const m of v.meta) {
    const blob = unb64u(JSON.parse(m.column).$sealed);
    if (JSON.stringify(JSON.parse(store.open(key, blob, `meta/${m.k}`).toString('utf8'))) !== JSON.stringify(m.value)) throw new Error(`${label}: meta ${m.k}`);
    n++;
  }
  for (const p of v.plain_text) {
    if (store.openText(key, p.column, 'person-name') !== p.reads_as) throw new Error(`${label}: plain text`);
    n++;
  }
  return n;
}
