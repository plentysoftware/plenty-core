// Turns a Plenty document (Markdown, first line "YYYYMMDD · Title · X.Y.Z") into a PDF in the Plenty look:
// the Plenty Software logo and the document's name at the top, navy command boxes, green headings with a gold
// rule, and "name · page N of M" at the foot of every page. Uses Fedora's headless Chromium (docs/SETUP-FEDORA.md).
//
//   node tools/docs-pdf/make-pdf.mjs <document.md> <output.pdf>
//
// Only the Markdown our documents use: headings, paragraphs, **bold**, `code`, code blocks, "- " lists, tables.

import { readFileSync, writeFileSync, mkdtempSync, rmSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { spawn } from 'node:child_process';

const HERE = dirname(fileURLToPath(import.meta.url));
const CHROME = process.env.PLENTY_CHROME ?? '/usr/lib64/chromium-browser/headless_shell';
const [input, output] = process.argv.slice(2);
if (!input || !output) {
  console.error('Give a document and where the PDF goes, for example: node tools/docs-pdf/make-pdf.mjs "quick start 1.2.0.md" "quick start 1.2.0.pdf"');
  process.exit(2);
}
if (!existsSync(CHROME)) {
  console.error(`Headless Chromium isn't at ${CHROME}. Install it with: sudo dnf install chromium-headless`);
  process.exit(2);
}

// ---- Markdown to HTML (the small part our documents use) ----

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const inline = (s) =>
  esc(s)
    .replace(/`([^`]+)`/g, (_, c) => `<code>${c}</code>`)
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');

function toHtml(lines) {
  const out = [];
  let i = 0;
  let afterTitle = false;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
      continue;
    }
    if (line.startsWith('```')) {
      const code = [];
      i++;
      while (i < lines.length && !lines[i].startsWith('```')) code.push(lines[i++]);
      i++;
      out.push(`<pre><code>${esc(code.join('\n'))}</code></pre>`);
      continue;
    }
    const h = /^(#{1,3}) (.*)$/.exec(line);
    if (h) {
      const n = h[1].length;
      out.push(`<h${n}>${inline(h[2])}</h${n}>`);
      afterTitle = n === 1;
      i++;
      continue;
    }
    if (line.startsWith('|')) {
      const rows = [];
      while (i < lines.length && lines[i].startsWith('|')) rows.push(lines[i++]);
      const cells = (r) => r.replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
      const [head, , ...body] = rows;
      out.push(`<table><thead><tr>${cells(head).map((c) => `<th>${inline(c)}</th>`).join('')}</tr></thead><tbody>${body.map((r) => `<tr>${cells(r).map((c) => `<td>${inline(c)}</td>`).join('')}</tr>`).join('')}</tbody></table>`);
      continue;
    }
    if (/^- /.test(line)) {
      const items = [];
      while (i < lines.length && /^(- |  )/.test(lines[i])) {
        if (lines[i].startsWith('- ')) items.push(lines[i].slice(2));
        else items[items.length - 1] += ' ' + lines[i].trim();
        i++;
      }
      out.push(`<ul>${items.map((t) => `<li>${inline(t)}</li>`).join('')}</ul>`);
      continue;
    }
    const para = [];
    while (i < lines.length && lines[i].trim() && !/^(#|```|\||- )/.test(lines[i])) para.push(lines[i++].trim());
    out.push(`<p${afterTitle ? ' class="lead"' : ''}>${inline(para.join(' '))}</p>`);
    afterTitle = false;
  }
  return out.join('\n');
}

const text = readFileSync(input, 'utf8').replace(/\r\n/g, '\n');
const [first, ...rest] = text.split('\n');
if (!/^\d{8} · .+ · \d+\.\d+\.\d+$/.test(first.trim())) {
  console.error(`The first line should be "YYYYMMDD · Title · X.Y.Z", but it's: ${first}`);
  process.exit(2);
}
const name = first.trim();
const logo = readFileSync(join(HERE, 'plenty-software.svg'), 'utf8');
const html = `<!doctype html><html lang="en-AU"><head><meta charset="utf-8"><title>${esc(name)}</title>
<style>${readFileSync(join(HERE, 'style.css'), 'utf8')}</style></head><body>
<header><div class="logo">${logo}</div><div><div class="org">Plenty Software</div><div class="name">${esc(name)}</div></div></header>
${toHtml(rest)}
</body></html>`;

// ---- Print with headless Chromium (its control channel, for the page footer) ----

const work = mkdtempSync(join(tmpdir(), 'plenty-pdf-'));
const page = join(work, 'page.html');
writeFileSync(page, html);
const chrome = spawn(CHROME, ['--headless', '--disable-gpu', '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-background-networking', '--disable-sync', '--metrics-recording-only', '--disable-breakpad', `--user-data-dir=${join(work, 'profile')}`, '--remote-debugging-port=0', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
try {
  const wsUrl = await new Promise((ok, fail) => {
    let err = '';
    chrome.stderr.on('data', (d) => {
      err += d;
      const m = /DevTools listening on (ws:\/\/\S+)/.exec(err);
      if (m) ok(m[1]);
    });
    chrome.on('exit', (c) => fail(new Error(`Chromium stopped (${c}): ${err.slice(-400)}`)));
  });
  const ws = new WebSocket(wsUrl);
  await new Promise((ok, fail) => {
    ws.onopen = ok;
    ws.onerror = fail;
  });
  let id = 0;
  const waiting = new Map();
  const events = [];
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && waiting.has(msg.id)) {
      const { ok, fail } = waiting.get(msg.id);
      waiting.delete(msg.id);
      if (msg.error) fail(new Error(msg.error.message));
      else ok(msg.result);
    } else if (msg.method) events.push(msg);
  };
  const send = (method, params = {}, sessionId) =>
    new Promise((ok, fail) => {
      const n = ++id;
      waiting.set(n, { ok, fail });
      ws.send(JSON.stringify({ id: n, method, params, ...(sessionId ? { sessionId } : {}) }));
    });
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
  await send('Page.enable', {}, sessionId);
  await send('Page.navigate', { url: pathToFileURL(page).href }, sessionId);
  for (let t = 0; t < 200 && !events.some((e) => e.method === 'Page.loadEventFired'); t++) await new Promise((r) => setTimeout(r, 50));
  await send('Runtime.evaluate', { expression: 'document.fonts.ready.then(() => true)', awaitPromise: true }, sessionId);
  const foot = `<div style="width:100%;text-align:center;font:9px Inter,sans-serif;color:#0F1F3A">${esc(name)} · page <span class="pageNumber"></span> of <span class="totalPages"></span></div>`;
  const { data } = await send('Page.printToPDF', { paperWidth: 8.27, paperHeight: 11.69, marginTop: 0.75, marginBottom: 0.75, marginLeft: 0.59, marginRight: 0.59, printBackground: true, displayHeaderFooter: true, headerTemplate: '<span></span>', footerTemplate: foot, preferCSSPageSize: false }, sessionId);
  writeFileSync(resolve(output), Buffer.from(data, 'base64'));
  ws.close();
  console.log(`wrote ${output}`);
} finally {
  chrome.kill('SIGTERM');
  rmSync(work, { recursive: true, force: true });
}
