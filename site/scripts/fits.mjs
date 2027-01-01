// What does not fit: opens the built site (dist) in many sizes and says what runs out of the screen, is cut off, or is too small for a finger.
//   node scripts/fits.mjs                       all pages in English, from an iPhone SE to a 4K screen
//   node scripts/fits.mjs ru,hu se1,ip15 vpn/   languages, sizes, pages
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname } from 'node:path';
import { chromium } from 'playwright';

const SIZES = { se1: [320, 568, 2, 1], galaxy: [360, 740, 3, 1], se3: [375, 667, 2, 1], ip15: [393, 852, 3, 1], promax: [430, 932, 3, 1], 'ip-land': [852, 393, 3, 1], fold: [600, 960, 2, 1], ipad: [768, 1024, 2, 1], 'ipad-air': [820, 1180, 2, 1], 'ipad-land': [1180, 820, 2, 1], small: [1024, 700, 1, 0], 'air-zoom': [1280, 720, 2, 0], air13: [1440, 820, 2, 0], pro14: [1512, 900, 2, 0], pro16: [1728, 1030, 2, 0], fhd: [1920, 970, 1, 0], qhd: [2560, 1300, 1, 0], uhd: [3840, 2000, 1, 0] };
const PAGES = ['', 'vpn/', 'features/', 'from-qbittorrent/', 'how-it-works/', 'releases/', 'help/', 'download/', 'keyboard/', 'awards/', 'brand/', 'press/', '404.html'];
const [langs = 'en', sizes = Object.keys(SIZES).join(), pages = PAGES.join()] = process.argv.slice(2), dist = new URL('../dist/', import.meta.url), TYPE = { '.html': 'text/html', '.css': 'text/css', '.js': 'text/javascript', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.woff2': 'font/woff2', '.json': 'application/json' };
const server = createServer(async (q, r) => { const at = decodeURIComponent(q.url.split('?')[0]), f = new URL(`.${at}${at.endsWith('/') ? 'index.html' : ''}`, dist); try { const b = await readFile(f); r.writeHead(200, { 'Content-Type': TYPE[extname(f.pathname)] ?? 'application/octet-stream' }).end(b); } catch { r.writeHead(404).end(); } }).listen(0, '127.0.0.1');
await new Promise((ok) => server.once('listening', ok)); const root = `http://127.0.0.1:${server.address().port}/`;

function look(touch) {
  const out = [], V = document.documentElement.clientWidth, say = (k, e, more) => { const s = `${k} ${path(e)}${more ? ` ${more}` : ''}`; if (out.length < 60 && !out.includes(s)) out.push(s); };
  const name = (e) => e.tagName.toLowerCase() + (e.id ? `#${e.id}` : '') + (e.getAttribute('class') ?? '').split(/\s+/).filter(Boolean).slice(0, 2).map((c) => `.${c}`).join(''), path = (e) => { const l = []; for (let n = e, i = 0; n && n !== document.body && i < 3; n = n.parentElement, i++) l.unshift(name(n)); return l.join('>'); };
  const cut = (e) => { for (let n = e.parentElement; n && n !== document.body; n = n.parentElement) if (/hidden|clip|auto|scroll/.test(getComputedStyle(n).overflowX)) return n; return null; };
  if (document.documentElement.scrollWidth > V + 1) say('the page is wider than the screen:', document.body, `${document.documentElement.scrollWidth} > ${V}`);
  for (const e of document.querySelectorAll('body *')) {
    if (e.tagName === 'LEGEND' || e.closest('dialog, [hidden], .vh, svg, .app, [aria-hidden=true]')) continue; const r = e.getBoundingClientRect(), s = getComputedStyle(e); if (!r.width || !r.height || s.visibility === 'hidden' || +s.opacity < .05) continue; const c = cut(e);
    if ((r.right > V + 1 || r.left < -1) && !c && s.position !== 'fixed') say('out of the screen:', e);
    if ([...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) { const g = document.createRange(); g.selectNodeContents(e); const q = g.getBoundingClientRect(), b = c && /hidden|clip/.test(getComputedStyle(c).overflowX) && s.textOverflow !== 'ellipsis' ? c.getBoundingClientRect() : null; if (b && q.width && (q.right > b.right + 2 || q.left < b.left - 2) && q.left < b.right && q.right > b.left) say('cut off:', e, `by ${name(c)}, “${e.textContent.trim().slice(0, 30)}”`); }
    if (touch && e.matches('button, a, summary, select, label') && !e.closest('p, dd, li p, .kb-board') && (r.height < 36 || r.width < 32)) say('small for a finger:', e);
  }
  return out;
}
const found = new Map(), work = langs.split(',').flatMap((l) => sizes.split(',').map((s) => [l, s])), browser = await chromium.launch();
await Promise.all(Array.from({ length: 5 }, async () => {
  for (let job; (job = work.shift());) {
    const [l, s] = job, [width, height, deviceScaleFactor, touch] = SIZES[s], c = await browser.newContext({ viewport: { width, height }, deviceScaleFactor, isMobile: !!touch, hasTouch: !!touch }); await c.route('**/api.github.com/**', (r) => r.abort());
    for (const p of pages.split(',')) { const t = await c.newPage(); t.on('pageerror', (e) => { const k = `${p || 'home'}  error: ${e.message.slice(0, 160)}`; found.set(k, [...(found.get(k) ?? []), `${l}:${s}`]); }); await t.goto(root + (l === 'en' ? '' : `${l}/`) + p); await t.evaluate(async () => { for (let y = 0; y < document.documentElement.scrollHeight; y += innerHeight * .8) { scrollTo({ top: y, behavior: 'instant' }); await new Promise((ok) => setTimeout(ok, 50)); } }); for (const x of await t.evaluate(look, !!touch)) { const k = `${p || 'home'}  ${x}`; found.set(k, [...(found.get(k) ?? []), `${l}:${s}`]); } await t.close(); }
    await c.close();
  }
}));
await browser.close(); server.close(); for (const k of [...found.keys()].sort()) console.log(`${k}  |  ${found.get(k).join(' ')}`); console.log(found.size ? `${found.size} places` : 'everything fits');
