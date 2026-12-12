// vectors/share, vectors/rights and vectors/ids, from today's Node server.
//
// share:  share strings through the server's own parseShare / formatShare / rightOf / viewOnlyShare (src/store.mjs).
// rights: who can see a record, from the real store's canSee, with real people in it (one admin, two others).
// ids:    which record ids each kind of person may make, from a real server driven the way phones drive it
//         (plenty-connect's test/blackbox helpers), because those rules live inside the sync handler. Ids that hold
//         a generated phone or person id are written as patterns: {own phone}, {other phone}, {me}, {other person}.

import { mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { pathToFileURL } from 'node:url';

export const PEOPLE = { alice: 'per_alice001', bob: 'per_bob00001', carol: 'per_carol001', dave: 'per_dave0001' };
const { alice: A, bob: B, carol: C } = PEOPLE;

export const SHARES = [
  null, '', 'private', 'household', 'household:view', `household;${B}=view`, `household:view;${B}=edit`, `household:view;${B}=view`,
  `household;${B}=view,${C}=view`, 'household;', `household;${B}`, `household:view;${B}`, `people:${B}`, `people:${B},${C}:view`,
  `people:${B}=edit,${C}=view`, `people:${B}=view,${C}=view`, `people:${B}=admin`, 'people:', 'people:,,', `people:${B},${B}=view`,
  `people:${B}=edit;${C}=view`, 'people:bob smith=edit', 'people:per.dot0001=edit', `people:${'x'.repeat(64)}=edit`, `people:${'x'.repeat(65)}=edit`,
  'people:zoë=edit', 'people:=edit', `people:${B}=b=c`, 'HOUSEHOLD', 'household:VIEW', 'household:view:view', ' household', 'everyone', 'people',
];
const PERSONS = [A, B, C, PEOPLE.dave, null];

export function makeShare(store, source) {
  const cases = SHARES.map((share) => {
    const p = store.parseShare(share);
    return {
      share,
      parsed: { kind: p.kind, view: p.view, people: p.people, rights: p.rights },
      formatted: store.formatShare(p),
      view_only: store.viewOnlyShare(share),
      right_of: Object.fromEntries(PERSONS.filter(Boolean).map((who) => [who, store.rightOf(share, who)])),
    };
  });
  return {
    about: "Share strings (plenty-connect/src/store.mjs parseShare, formatShare, rightOf, viewOnlyShare; docs/protocol.md). 'formatted' is the tidy form the server keeps; 'right_of' is what each person can do (edit, view or null), not counting owning it. People are made-up ids.",
    source,
    people: PEOPLE,
    cases,
  };
}

export function checkShare(v, label, store) {
  const differ = [];
  let n = 0;
  for (const c of v.cases) {
    if (c.parsed) {
      const p = store.parseShare(c.share);
      if (JSON.stringify({ kind: p.kind, view: p.view, people: p.people, rights: p.rights }) !== JSON.stringify(c.parsed)) throw new Error(`${label}: parse ${JSON.stringify(c.share)}`);
      if (store.viewOnlyShare(c.share) !== c.view_only) throw new Error(`${label}: view-only ${JSON.stringify(c.share)}`);
      n += 2;
    }
    if (store.formatShare(store.parseShare(c.share)) !== c.formatted) differ.push(`format ${JSON.stringify(c.share)}: Node says ${JSON.stringify(store.formatShare(store.parseShare(c.share)))}, file says ${JSON.stringify(c.formatted)}`);
    n++;
    for (const [who, right] of Object.entries(c.right_of)) {
      if (store.rightOf(c.share, who) !== right) differ.push(`right of ${who} in ${JSON.stringify(c.share)}: Node says ${store.rightOf(c.share, who)}, file says ${right}`);
      n++;
    }
  }
  // Differences Declan has decided (vectors/share/known-differences.json: Rust follows Node) are accepted; any other fails.
  const known = new Set((v.known_differences ?? []).map((k) => `format ${JSON.stringify(k.share)}: Node says ${JSON.stringify(k.node)}, file says ${JSON.stringify(k.kotlin)}`));
  const unknown = differ.filter((d) => !known.has(d));
  if (unknown.length) throw new Error(`${unknown.length} of ${n} share checks differ:\n${unknown.join('\n')}`);
  return n - differ.length;
}

// ---- rights: the real store ----

async function withStore(connectDir, fn) {
  const { openStore } = await import(pathToFileURL(join(connectDir, 'src/store.mjs')).href);
  const dir = mkdtempSync(join(tmpdir(), 'pc-vectors-'));
  const S = openStore(dir, { env: {} });
  try {
    return await fn(S);
  } finally {
    S.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

function rightsShares(people) {
  const { admin, bob, carol } = people;
  return ['private', 'household', 'household:view', `household:view;${bob}=edit`, `household;${carol}=view`, `people:${bob}=edit`, `people:${bob}=view,${carol}=edit`, `people:${carol}`, 'people:'];
}

async function rightsTable(connectDir) {
  return withStore(connectDir, (S) => {
    const people = { admin: S.addPerson('Alice', true).id, bob: S.addPerson('Bob').id, carol: S.addPerson('Carol').id, stranger: 'per_nobody01' };
    const owners = { admin: people.admin, bob: people.bob, household: 'household' };
    const rows = [];
    for (const share of rightsShares(people)) {
      for (const [ownerName, owner] of Object.entries(owners)) {
        for (const [who, person] of Object.entries(people)) {
          rows.push({ who, owner: ownerName, share: share.replaceAll(people.bob, '{bob}').replaceAll(people.carol, '{carol}'), can_see: S.canSee(person, owner, share) });
        }
      }
    }
    return rows;
  });
}

export async function makeRights(connectDir, source) {
  return {
    about: "Who can see a record (plenty-connect/src/store.mjs canSee): its owner; for the household's own records ('household'), every admin; and anyone its share gives edit or view. admin is an admin, bob and carol are not, stranger isn't on the server. {bob} and {carol} stand for their person ids.",
    source,
    rows: await rightsTable(connectDir),
  };
}

export async function checkRights(v, label, connectDir) {
  const now = await rightsTable(connectDir);
  const key = (r) => `${r.who}|${r.owner}|${r.share}`;
  const have = new Map(now.map((r) => [key(r), r.can_see]));
  for (const r of v.rows) if (have.get(key(r)) !== r.can_see) throw new Error(`${label}: ${key(r)}`);
  return v.rows.length;
}

// ---- ids: a real server, driven like phones ----

const ID_CASES = [
  ['notes', 'n_{who}1', 'a random id'],
  ['notes', '{own phone}.n1', 'starts with this phone'],
  ['notes', '{other phone}.n1', "starts with someone else's phone"],
  ['notes', '{me}.n1', 'starts with my person id'],
  ['notes', '{other person}.n1', "starts with someone else's person id"],
  ['settings', 'files-{me}', 'an app name, then my person id (Files and Gallery settings)'],
  ['settings', 'files-{other person}', "an app name, then someone else's person id"],
  ['notes', 'household.{who}1', "the household's"],
  ['notes', 'ha.{who}1', "Home Assistant's"],
  ['notes', 'ha_{who}1', "Home Assistant's"],
  ['notes', 'link_{who}1', "a calendar link's"],
  ['notes', '__proto__', 'a reserved word'],
  ['notes', 'a b{who}', 'a space'],
  ['notes', '{who}' + 'x'.repeat(127), '128 characters, the most'],
  ['notes', '{who}' + 'x'.repeat(128), '129 characters, one too many'],
  ['notes', '', 'empty'],
  ['weather', '{me}.places', "Weather's places, mine"],
  ['weather', '{me}.settings', "Weather's settings, mine"],
  ['weather', '{other person}.places', "Weather's places, someone else's"],
  ['weather', 'w_{who}1', 'Weather, any other id'],
  ['mailsettings', '{own phone}.mail', "a Mail settings backup named by this phone"],
  ['mailsettings', 'm_{who}1', 'a Mail settings backup with any other id'],
  ['zzz', 'z_{who}1', "a collection this server doesn't have"],
  ['Zzz!', 'z_{who}1', 'a collection name that can never be one'],
];

async function idsTable(connectDir) {
  const lib = await import(pathToFileURL(join(connectDir, 'test/blackbox/lib.mjs')).href);
  const T = await lib.startServer();
  try {
    const alice = await lib.joinAs(T, 'Alice', { person: T.adminId });
    const bob = await lib.joinAs(T, 'Bob');
    const rows = [];
    for (const [who, letter, me, other] of [['admin', 'a', alice, bob], ['bob', 'b', bob, alice]]) {
      for (const [c, form, what] of ID_CASES) {
        const id = form
          .replaceAll('{who}', letter)
          .replaceAll('{own phone}', me.id.slice(0, 12))
          .replaceAll('{other phone}', other.id.slice(0, 12))
          .replaceAll('{me}', me.person)
          .replaceAll('{other person}', other.person);
        const r = await lib.sync(me, { c, id, data: { kind: form.endsWith('.settings') ? 'settings' : 'places', title: 'x' } });
        rows.push({ who, c, id_form: form, what, ok: r.ok === true, error: r.error ?? null, message: r.message ?? null });
      }
    }
    return rows;
  } finally {
    await T.close();
  }
}

export async function makeIds(connectDir, source) {
  return {
    about: "Which record ids each kind of person may make (plenty-connect/src/api.mjs, POST /api/v1/sync), from a real server driven the way phones drive it. who: 'admin' or 'bob' (not an admin). In id_form, {who} is one letter (a for admin, b for bob, so lengths are exact), {own phone} is the first 12 characters of the phone's own id (dev_ and 8), {other phone} is the other person's, {me} and {other person} are person ids. Each case was the first time that id was used.",
    source,
    rows: await idsTable(connectDir),
  };
}

export async function checkIds(v, label, connectDir) {
  const now = await idsTable(connectDir);
  const key = (r) => `${r.who}|${r.c}|${r.id_form}`;
  const have = new Map(now.map((r) => [key(r), `${r.ok}|${r.error}|${r.message}`]));
  for (const r of v.rows) if (have.get(key(r)) !== `${r.ok}|${r.error}|${r.message}`) throw new Error(`${label}: ${key(r)}: now ${have.get(key(r))}`);
  return v.rows.length;
}
