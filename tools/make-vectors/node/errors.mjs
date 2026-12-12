// vectors/errors: every problem the Node server can give, with its code and words, and real error answers.
//
// The catalogue is read from the server's own source (every `new HttpError(status, code, words)` and every
// answer written directly as `error: code, message: words`: per-record sync results and a few whole answers), so nothing is re-typed. Words built from variables are kept as their
// template, marked `template: true`. The answers are recorded from the real server code, so the shape of an error
// answer ({ ...extra, error, message }) is pinned down too.

import { readFileSync, readdirSync, mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { pathToFileURL } from 'node:url';

/** The top-level arguments of a call starting at `i` (just after its opening bracket). */
function callArgs(text, i) {
  const args = [];
  let depth = 0;
  let cur = '';
  while (i < text.length) {
    const ch = text[i];
    if (ch === "'" || ch === '"' || ch === '`') {
      let j = i + 1;
      while (j < text.length && text[j] !== ch) j += text[j] === '\\' ? 2 : 1;
      cur += text.slice(i, j + 1);
      i = j + 1;
      continue;
    }
    if ('([{'.includes(ch)) depth++;
    if (')]}'.includes(ch)) {
      if (depth === 0) {
        args.push(cur.trim());
        return args;
      }
      depth--;
    }
    if (ch === ',' && depth === 0) {
      args.push(cur.trim());
      cur = '';
    } else cur += ch;
    i++;
  }
  return args;
}

/** A string literal's text, or null when the argument isn't one. Template strings keep their ${…} parts. */
function literal(arg) {
  const m = /^(['"`])([\s\S]*)\1$/.exec(arg ?? '');
  if (!m) return null;
  const body = m[2];
  if (m[1] === '`') return { text: body, template: body.includes('${') };
  return { text: body.replace(/\\(['"\\])/g, '$1').replace(/\\n/g, '\n'), template: false };
}

const lineOf = (text, i) => text.slice(0, i).split('\n').length;

export function catalogue(connectDir) {
  const srcDir = join(connectDir, 'src');
  const thrown = [];
  const written = [];
  for (const file of readdirSync(srcDir).filter((f) => f.endsWith('.mjs')).sort()) {
    const text = readFileSync(join(srcDir, file), 'utf8');
    for (const m of text.matchAll(/new HttpError\(/g)) {
      const args = callArgs(text, m.index + m[0].length);
      const code = literal(args[1]);
      const words = literal(args[2]);
      thrown.push({
        where: `src/${file}:${lineOf(text, m.index)}`,
        status: /^\d+$/.test(args[0]) ? Number(args[0]) : args[0],
        code: code ? code.text : null,
        code_from: code ? undefined : args[1],
        words: words ? words.text : null,
        template: words ? words.template || undefined : undefined,
        words_from: words ? undefined : args[2],
        extra: args[3] ? true : undefined,
      });
    }
    for (const m of text.matchAll(/\berror: '([a-z0-9-]+)'(?:\s*,\s*message: ('(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*"|`[^`]*`))?/g)) {
      const words = m[2] ? literal(m[2]) : null;
      written.push({ where: `src/${file}:${lineOf(text, m.index)}`, code: m[1], words: words ? words.text : null, template: words?.template || undefined });
    }
  }
  return { thrown, written };
}

/** Real error answers from the server code, started in a throwaway folder. */
async function answers(connectDir) {
  const { makeServer } = await import(pathToFileURL(join(connectDir, 'src/server.mjs')).href);
  const dir = mkdtempSync(join(tmpdir(), 'pc-vectors-'));
  const app = makeServer({ dataDir: dir, env: { PLENTY_SETUP_CODE: 'ABCD-EFGH-IJKL' }, log: () => {}, timers: false });
  await new Promise((r) => app.server.listen(0, '127.0.0.1', r));
  const base = `http://127.0.0.1:${app.server.address().port}`;
  const ask = async (name, method, path, { headers = {}, body } = {}) => {
    const r = await fetch(base + path, { method, headers, body });
    const text = await r.text();
    let json = null;
    try {
      json = JSON.parse(text);
    } catch {
      /* not JSON */
    }
    return { name, method, path, request_headers: headers, request_body: body ?? null, status: r.status, body: json };
  };
  try {
    const out = [await ask('a phone request before the server is set up', 'GET', '/api/v1/hello')];
    const setup = await ask('setting up (so the cases below reach the checks they are about)', 'POST', '/api/v1/setup', { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ setupCode: 'ABCD-EFGH-IJKL', houseName: 'Home', yourName: 'Alice', passphrase: 'bin night kettle reef' }) });
    if (setup.status !== 200) throw new Error(`setting up the throwaway server failed: ${JSON.stringify(setup.body)}`);
    return [
      ...out,
      await ask('an unknown API address', 'GET', '/api/v1/no-such-thing'),
      await ask('a phone request with no signature', 'GET', '/api/v1/hello'),
      await ask('a signature header that is not ours', 'GET', '/api/v1/hello', { headers: { Authorization: 'Bearer abc' } }),
      await ask('a signed request from a phone that never joined', 'GET', '/api/v1/hello', { headers: { Authorization: 'PlentyConnect1 d=dev_TestPhone001, t=1797052555000, n=nonceAAAAAAAAAAAAAAAA, s=abc, v=2' } }),
      await ask('a bad box header', 'GET', '/api/v1/hello', { headers: { 'X-Plenty-Box': 'v1 abc' } }),
      await ask('setting up again once it is set up', 'POST', '/api/v1/setup', { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ setupCode: 'WXYZ-WXYZ-WXYZ', houseName: 'Home', yourName: 'Alice', passphrase: 'bin night kettle reef' }) }),
      await ask('a web page change without signing in', 'PUT', '/api/v1/web/addresses', { headers: { 'Content-Type': 'application/json' }, body: '{}' }),
      await ask('posting to the web page itself', 'POST', '/index.html'),
    ];
  } finally {
    await new Promise((r) => app.server.close(r));
    app.store.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

export async function makeErrors(connectDir, source) {
  const { thrown, written } = catalogue(connectDir);
  const codes = [...new Set([...thrown.map((t) => t.code), ...written.map((p) => p.code)].filter(Boolean))].sort();
  return {
    about: "Every problem the Node server can give (plenty-connect/src), with its HTTP status, code and words, and real error answers. An error answer is JSON: { ...extra, error: <code>, message: <words> }, and over the encrypted link it is boxed like any answer. Words marked template: true are built from values (shown as ${...}).",
    source,
    answer_shape: ['...extra', 'error', 'message'],
    server_error: { status: 500, error: 'server', message: 'Something went wrong on the server. Check its log.' },
    codes,
    written_codes: [...new Set(written.map((p) => p.code))].sort(),
    thrown,
    written: written,
    answers: await answers(connectDir),
  };
}

export async function checkErrors(v, label, connectDir) {
  let n = 0;
  if (v.thrown) {
    const now = catalogue(connectDir);
    const key = (t) => `${t.status}|${t.code}|${t.words}`;
    const have = new Set([...now.thrown.map(key), ...now.written.map((p) => `written|${p.code}|${p.words}`)]);
    for (const t of v.thrown) {
      if (!have.has(key(t))) throw new Error(`${label}: the server no longer has ${t.status} ${t.code} "${t.words}" (was at ${t.where})`);
      n++;
    }
    for (const p of v.written) {
      if (!have.has(`written|${p.code}|${p.words}`)) throw new Error(`${label}: the server no longer writes ${p.code} (was at ${p.where})`);
      n++;
    }
    const fresh = await answers(connectDir);
    for (const a of v.answers) {
      const b = fresh.find((f) => f.name === a.name);
      if (!b || b.status !== a.status || JSON.stringify(b.body) !== JSON.stringify(a.body)) throw new Error(`${label}: answer "${a.name}" changed`);
      n++;
    }
  }
  if (v.words) {
    // the Kotlin file: plain words for every code the server writes, never the bare code
    for (const [code, words] of Object.entries(v.words)) {
      if (!words || words === code || !/[a-z]/.test(words)) throw new Error(`${label}: no plain words for ${code}`);
      n++;
    }
  }
  return n;
}
