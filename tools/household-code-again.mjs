// A new join link for the Household check's walk after a reinstall: a code joins once and lasts 15 minutes, so the
// first walk's can't be used again. Made for the same person (so the server takes the phone back as the same device,
// by its group and install) with the web page's sign-in that tools/screens-household.mjs kept in
// PLENTY_HOUSEHOLD_STATE. Prints the link.
import { readFileSync } from 'node:fs';

const { base, cookie, person } = JSON.parse(readFileSync(process.env.PLENTY_HOUSEHOLD_STATE, 'utf8'));
const r = await fetch(`${base}/api/v1/web/invite`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json', Cookie: cookie, Origin: base },
  body: JSON.stringify({ person }),
});
const j = await r.json().catch(() => ({}));
if (r.status !== 200 || !j.link) throw new Error(`invite: ${r.status} ${JSON.stringify(j)}`);
console.log(j.link);
