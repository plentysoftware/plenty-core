// Takes every shared string from the Kotlin shared code (plenty-apps/commons/src/main/res/values/*.xml) into
// crates/plenty-ui/words/en.json, so the Rust screens say exactly what the Kotlin apps say (rule 12).
//   node tools/words/extract.mjs [path to plenty-apps]           writes the file
//   node tools/words/extract.mjs [path to plenty-apps] --check   says whether it's up to date (exit 1 if not)
import { readFileSync, writeFileSync, readdirSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const check = args.includes('--check');
const apps = args.find((a) => !a.startsWith('--')) ?? join(process.env.HOME, 'plenty', 'plenty-apps');
const dir = join(apps, 'commons/src/main/res/values');
const out = join(here, '../../crates/plenty-ui/words/en.json');

// Android's string escapes: \' \" \n \t \\ \@ \?, unicode \uXXXX; surrounding quotes keep spaces; markup tags dropped
function unescape(s) {
  let t = s.trim();
  if (t.startsWith('"') && t.endsWith('"') && t.length >= 2) t = t.slice(1, -1);
  t = t.replace(/<[^>]+>/g, '');
  t = t.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n))).replace(/&amp;/g, '&');
  return t.replace(/\\u([0-9a-fA-F]{4})|\\(.)/g, (_, u, c) => (u ? String.fromCharCode(parseInt(u, 16)) : c === 'n' ? '\n' : c === 't' ? '\t' : c));
}

const words = {};
for (const f of readdirSync(dir).filter((f) => f.endsWith('.xml')).sort()) {
  const xml = readFileSync(join(dir, f), 'utf8');
  for (const m of xml.matchAll(/<string\s+name="([^"]+)"([^>]*)>([\s\S]*?)<\/string>/g)) {
    if (/translatable="false"/.test(m[2]) && !m[1].startsWith('plenty_')) continue;
    if (!m[1].startsWith('plenty_') && !['settings', 'cancel', 'ok', 'save', 'delete', 'undo'].includes(m[1])) continue;
    words[m[1]] = unescape(m[3]);
  }
}
const commit = existsSync(join(apps, '.git')) ? execFileSync('git', ['-C', apps, 'rev-parse', 'HEAD']).toString().trim() : 'unknown';
const sorted = Object.fromEntries(Object.keys(words).sort().map((k) => [k, words[k]]));
const body = JSON.stringify({ about: 'Every shared string from the Kotlin shared code (plenty-apps commons res/values), for plenty-ui. Written by tools/words/extract.mjs; never edited by hand.', source: { plenty_apps: commit }, words: sorted }, null, 1) + '\n';
if (check) {
  const old = existsSync(out) ? JSON.parse(readFileSync(out, 'utf8')).words : {};
  const same = JSON.stringify(old) === JSON.stringify(sorted);
  console.log(same ? 'words up to date' : 'words differ from the Kotlin shared code: run tools/words/extract.mjs');
  process.exit(same ? 0 : 1);
}
writeFileSync(out, body);
console.log(`wrote ${Object.keys(sorted).length} words`);
