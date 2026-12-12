// vectors/backup: a small real server backup made by today's Node server, and what's in it.
//
// The Rust server must open today's data folder (plenty.db and keys.json) as it is (Rust plan §6, rule 2), and a
// server backup is exactly that: DATA_DIR/backups/<date>/plenty.db (made with VACUUM INTO; record data still sealed
// with the data key) plus files/. keys.json isn't in a backup, so it's recorded beside it. Everything in it is
// made up. 'contents' is what the server itself reads back out, for Rust to match.

import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const RECORDS = [
  ['alice', { c: 'notes', id: 'n_shopping', data: { title: 'Shopping', body: 'Bread, milk, eggs' } }],
  ['alice', { c: 'notes', id: 'n_shared', data: { title: 'Holiday plans', body: 'Beach house, second week of January' }, share: 'household' }],
  ['alice', { c: 'todo', id: 't_bins', data: { title: 'Bins out', done: false }, share: 'household:view' }],
  ['bob', { c: 'notes', id: 'n_bob', data: { title: 'Zoë’s café ☕', body: 'Flat white, no sugar' } }],
  ['bob', { c: 'notes', id: 'n_gone', data: { title: 'Deleted soon' } }],
  ['bob', { c: 'notes', id: 'n_gone', deleted: true }],
];

export async function makeBackup(connectDir, source) {
  const lib = await import(pathToFileURL(join(connectDir, 'test/secure-lib.mjs')).href);
  const T = await lib.startServer();
  try {
    const alice = await lib.joinAs(T, 'Alice', { person: T.adminId });
    const bob = await lib.joinAs(T, 'Bob');
    const phones = { alice, bob };
    const results = [];
    const revs = new Map(); // a change to an existing record names the rev the server gave it (revs are server-wide)
    for (const [who, change] of RECORDS) {
      const key = `${change.c}/${change.id}`;
      const result = await lib.sync(phones[who], revs.has(key) ? { ...change, base: revs.get(key) } : change);
      if (result.rev) revs.set(key, result.rev);
      results.push({ who, c: change.c, id: change.id, result });
    }
    for (const r of results) if (!r.result.ok) throw new Error(`setting up the backup: ${r.who} ${r.c}/${r.id}: ${JSON.stringify(r.result)}`);
    const S = T.S;
    const backups = T.app.backups;
    backups.backUp();
    const [made] = backups.list();
    const folder = join(backups.dir, made.date);
    const files = existsSync(join(folder, 'files')) ? readdirSync(join(folder, 'files')).sort() : [];
    const person = (id) => {
      const p = S.person(id);
      return { id: p.id, name: p.name, admin: !!p.admin };
    };
    const contents = {
      people: [person(T.adminId), person(bob.person)],
      records: RECORDS.filter(([, ch], i, all) => all.findIndex(([, x]) => x.c === ch.c && x.id === ch.id) === i).map(([, ch]) => {
        const r = S.getRecord(ch.c, ch.id);
        return { c: ch.c, id: ch.id, owner: r.owner === T.adminId ? '{alice}' : r.owner === bob.person ? '{bob}' : r.owner, share: r.share, rev: r.rev, deleted: !!r.deleted, data: r.deleted ? null : S.readData(r) };
      }),
    };
    return {
      about: "A real Plenty Connect server backup, made by today's Node server (src/backup.mjs) with made-up people and records: the backup's plenty.db (base64url, a SQLite file, record data sealed with the data key) and the data folder's keys.json (never in a backup; given beside it). 'contents' is what the server reads back out: Rust must open the same plenty.db with the same keys.json and read the same. {alice} and {bob} stand for their person ids (in 'people').",
      source,
      backup_date: made.date,
      keys_json: readFileSync(join(T.dir, 'keys.json'), 'utf8'),
      plenty_db: readFileSync(join(folder, 'plenty.db')).toString('base64url'),
      files,
      contents,
    };
  } finally {
    await T.close();
  }
}

export async function checkBackup(v, label, connectDir) {
  // Open the recorded backup with today's Node store, and read the same contents back.
  const { mkdtempSync, writeFileSync, rmSync } = await import('node:fs');
  const { tmpdir } = await import('node:os');
  const { openStore } = await import(pathToFileURL(join(connectDir, 'src/store.mjs')).href);
  const dir = mkdtempSync(join(tmpdir(), 'pc-vectors-'));
  try {
    writeFileSync(join(dir, 'keys.json'), v.keys_json, { mode: 0o600 });
    writeFileSync(join(dir, 'plenty.db'), Buffer.from(v.plenty_db, 'base64url'), { mode: 0o600 });
    const S = openStore(dir, { env: {} });
    let n = 0;
    try {
      const ids = { '{alice}': v.contents.people[0].id, '{bob}': v.contents.people[1].id };
      for (const p of v.contents.people) {
        const got = S.person(p.id);
        if (!got || got.name !== p.name || !!got.admin !== p.admin) throw new Error(`${label}: person ${p.name}`);
        n++;
      }
      for (const r of v.contents.records) {
        const got = S.getRecord(r.c, r.id);
        const want = { owner: ids[r.owner] ?? r.owner, share: r.share, rev: r.rev, deleted: r.deleted, data: r.data };
        const have = { owner: got.owner, share: got.share, rev: got.rev, deleted: !!got.deleted, data: got.deleted ? null : S.readData(got) };
        if (JSON.stringify(have) !== JSON.stringify(want)) throw new Error(`${label}: ${r.c}/${r.id}: ${JSON.stringify(have)}`);
        n++;
      }
    } finally {
      S.close();
    }
    return n;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
