#!/usr/bin/env node
// The comparison tool (the Plenty Connect move to Rust, step 15): what two servers answered to the same calls.
//
//   node tools/compare/compare.mjs <folder A> <folder B> [--ignore <rules.json>]
//
// Each folder holds transcripts as the black-box suite writes them (PLENTY_RECORD=<folder>, and PLENTY_RECORD_WEB=1
// for the web page's calls too): one <test file>.json each, { calls: [{ method, path, request, status, answer }] }.
// The same suite run against two servers gives the same calls in the same order, so they're compared one by one.
//
// What can't be the same is set aside, the same way on both sides:
//   - random values (any run of 10+ id characters: dev_…, per_…, tokens, keys; and codes like ABCD-EFGH): each becomes
//     <id N>, numbered by first appearance in its own transcript, so an id must still turn up in the same places;
//   - the ports the tests' own servers get (not 8787);
//   - times: millisecond times and ISO times become <time>.
// Everything else (statuses, words, shapes, key order, revs, counts) has to match exactly. Exit 1 on any difference.
import { readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';

// any run of 10 or more id characters, whatever it's made of (a random value that happens to have no digits is still
// one), so the same things are set aside on both sides; a long word that's the same on both sides stays the same
const LONG = /(?<![A-Za-z0-9_-])[A-Za-z0-9_-]{10,}(?![A-Za-z0-9_-])/g;
// the ports the tests' own servers happen to get (the household's 8787 stays)
const PORT = /\b(127\.0\.0\.1|localhost|\[::1\]):(?!8787\b)\d{2,5}\b/g;
const CODE = /\b[A-Z0-9]{4}-[A-Z0-9]{4}(?:-[A-Z0-9]{4})?\b/g;
const ISO = /\b\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z\b/g;

/** One transcript's values with its random ones numbered and its times set aside. */
function normaliser() {
  const seen = new Map();
  const id = (v) => {
    if (!seen.has(v)) seen.set(v, `<id ${seen.size + 1}>`);
    return seen.get(v);
  };
  const text = (s) => s.replace(ISO, '<time>').replace(PORT, '$1:<port>').replace(CODE, id).replace(LONG, id);
  const walk = (v) => {
    if (typeof v === 'string') return text(v);
    if (typeof v === 'number') return v >= 1e12 && v < 1e13 ? '<time>' : v;
    if (Array.isArray(v)) return v.map(walk);
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [text(k), walk(x)]));
    return v;
  };
  return walk;
}

/** The first place two values differ, as a path, or null. Key order counts (answers are compared byte for byte). */
function differ(a, b, path = '') {
  if (typeof a !== typeof b || Array.isArray(a) !== Array.isArray(b) || (a === null) !== (b === null)) return { path, a, b };
  if (Array.isArray(a)) {
    if (a.length !== b.length) return { path: `${path}.length`, a: a.length, b: b.length };
    for (let i = 0; i < a.length; i++) {
      const d = differ(a[i], b[i], `${path}[${i}]`);
      if (d) return d;
    }
    return null;
  }
  if (a && typeof a === 'object') {
    const ka = Object.keys(a);
    const kb = Object.keys(b);
    if (ka.join('\n') !== kb.join('\n')) return { path: `${path} (keys)`, a: ka, b: kb };
    for (const k of ka) {
      const d = differ(a[k], b[k], `${path}.${k}`);
      if (d) return d;
    }
    return null;
  }
  return a === b ? null : { path, a, b };
}

const short = (v) => {
  const s = JSON.stringify(v);
  return s && s.length > 160 ? `${s.slice(0, 157)}...` : s;
};

/**
 * What can differ for a reason that isn't a difference between the servers, each with why: { file?, call, at, why }.
 * [call] matches "METHOD /path" and [at] the place in the answer (both regular expressions); [file] the transcript.
 */
const ignored = (rules, file, call, at) => rules.some((r) => !r.order && (!r.file || r.file === file) && new RegExp(r.call).test(call) && new RegExp(r.at).test(at));

/**
 * The same items in another order ({ call, order: true } rules): every array sorted, with random values all alike
 * (not numbered, as their numbering follows the order). Every item and every field still has to match.
 */
const unordered = (v) => {
  const generic = (x) => {
    if (typeof x === 'string') return x.replace(ISO, '<time>').replace(PORT, '$1:<port>').replace(CODE, '<id>').replace(LONG, '<id>').replace(/<id \d+>/g, '<id>');
    if (typeof x === 'number') return x >= 1e12 && x < 1e13 ? '<time>' : x;
    if (Array.isArray(x)) return x.map(generic).map((y) => JSON.stringify(y)).sort().map((y) => JSON.parse(y));
    if (x && typeof x === 'object') return Object.fromEntries(Object.entries(x).map(([k, y]) => [k, generic(y)]));
    return x;
  };
  return JSON.stringify(generic(v));
};
const reordered = (rules, file, call, a, b) => rules.some((r) => r.order && (!r.file || r.file === file) && new RegExp(r.call).test(call)) && unordered(a) === unordered(b);

export function compare(dirA, dirB, { log = console.log, ignore = [] } = {}) {
  const files = readdirSync(dirA).filter((f) => f.endsWith('.json')).sort();
  let calls = 0;
  let differences = 0;
  for (const f of files) {
    if (!existsSync(join(dirB, f))) {
      log(`${f}: only in ${dirA}`);
      differences++;
      continue;
    }
    const A = JSON.parse(readFileSync(join(dirA, f), 'utf8')).calls;
    const B = JSON.parse(readFileSync(join(dirB, f), 'utf8')).calls;
    const na = normaliser();
    const nb = normaliser();
    const n = Math.min(A.length, B.length);
    let shown = 0;
    if (A.length !== B.length) {
      log(`${f}: ${A.length} calls against ${B.length}`);
      differences++;
    }
    for (let i = 0; i < n; i++) {
      calls++;
      const a = na({ method: A[i].method, path: A[i].path, request: A[i].request, status: A[i].status, answer: A[i].answer });
      const b = nb({ method: B[i].method, path: B[i].path, request: B[i].request, status: B[i].status, answer: B[i].answer });
      const d = differ(a, b);
      const label = `${A[i].method} ${A[i].path}`;
      if (!d || ignored(ignore, f, label, d.path) || reordered(ignore, f, label, A[i].answer, B[i].answer)) continue;
      differences++;
      if (shown++ < 5) log(`${f} call ${i + 1} (${A[i].method} ${A[i].path}): ${d.path || '(the whole answer)'}\n    A: ${short(d.a)}\n    B: ${short(d.b)}`);
    }
    if (shown > 5) log(`${f}: and ${shown - 5} more`);
  }
  for (const f of readdirSync(dirB).filter((x) => x.endsWith('.json'))) {
    if (!existsSync(join(dirA, f))) {
      log(`${f}: only in ${dirB}`);
      differences++;
    }
  }
  log(`${files.length} files, ${calls} calls compared, ${differences} difference${differences === 1 ? '' : 's'}`);
  return differences;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const args = process.argv.slice(2);
  const at = args.indexOf('--ignore');
  const ignore = at >= 0 ? JSON.parse(readFileSync(args.splice(at, 2)[1], 'utf8')) : [];
  const [a, b] = args;
  if (!a || !b) {
    console.error('Usage: node tools/compare/compare.mjs <folder A> <folder B> [--ignore <rules.json>]');
    process.exit(2);
  }
  process.exit(compare(a, b, { ignore }) ? 1 : 0);
}
