// A test household for the Household check on an emulator (household.yml): sets up the Plenty Connect test server at
// PLENTY_TEST_URL with the app turned on (APP below, the app's key in Plenty Connect), and prints a join link for its
// admin, with the address the emulator reaches the computer at (10.0.2.2). The server and its test library come from
// a checkout of plenty-connect, at PLENTY_CONNECT_DIR. From Plenty Talk's (the Plenty Core 0.34.7 template).
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

// the app's key in Plenty Connect (Talk's is 'talk')
const APP = 'example';
const dir = process.env.PLENTY_CONNECT_DIR;
if (!dir) throw new Error('PLENTY_CONNECT_DIR is not set');
const { startServer, webOf, SETUP_CODE, PASS } = await import(pathToFileURL(join(dir, 'test/blackbox/lib.mjs')).href);
const T = await startServer({ setup: false });
const host = T.base.replace(/^https?:\/\//, '');
const s = await T.req('POST', '/api/v1/setup', { body: { setupCode: SETUP_CODE, houseName: 'The Testers', yourName: 'Alex', passphrase: PASS, apps: [APP] }, headers: { Host: host } });
if (s.status !== 200) throw new Error(`setup: ${JSON.stringify(s.json)}`);
T.cookie = s.headers.get('set-cookie').split(';')[0];
const web = webOf(T);
await web('PUT', '/api/v1/web/addresses', { home: `10.0.2.2:${new URL(T.base).port}` });
const inv = await web('POST', '/api/v1/web/invite', { person: s.json.person.id });
if (inv.status !== 200) throw new Error(`invite: ${JSON.stringify(inv.json)}`);
console.log(inv.json.link);
// a code joins once and lasts 15 minutes, so the walk after a reinstall (about 50 minutes later) asks for a new one
// for the same person (tools/household-code-again.mjs): kept here for it, the web page's sign-in and the person
const keep = process.env.PLENTY_HOUSEHOLD_STATE;
if (keep) {
  const { writeFileSync } = await import('node:fs');
  writeFileSync(keep, JSON.stringify({ base: T.base, cookie: T.cookie, person: s.json.person.id }));
}
