// The styles are written for the newest browsers and turned into what older ones understand: Safari 15.4 and 16, Chrome 105, Firefox 121.
// 1. "@scope (:root) to (.app)" keeps the styles of a page out of the drawn window. Safari has it since 17.4 and Firefox since 146, and a browser that
//    does not know it throws the whole block away. Each rule is written out instead, and only a name that the window uses too gets the condition.
// 2. A size in px becomes one in rem, so that the whole page grows together on a very wide screen (tokens.css) and with the text size of the reader.
import { readdirSync, readFileSync } from 'node:fs';

const app = new URL('../src/app/', import.meta.url);
/** Every word of the sources of the window: a class that is not among them cannot be met inside it */
const words = () => { const all = new Set(); for (const f of readdirSync(app, { recursive: true })) if (/\.(ts|css|astro)$/.test(f)) for (const w of readFileSync(new URL(String(f).replaceAll('\\', '/'), app), 'utf8').match(/[\w-]+/g) ?? []) all.add(w); return all; };
const OUT = ':where(:not(.app, .app *))';

/** Splits at commas or finds the last part of a selector, leaving brackets and strings whole */
const walk = (s, see) => { let deep = 0, quote = ''; for (let i = 0; i < s.length; i++) { const c = s[i]; if (c === '\\') { i++; continue; } if (quote) { if (c === quote) quote = ''; continue; } if (c === '"' || c === "'") { quote = c; continue; } if (c === '(' || c === '[') deep++; else if (c === ')' || c === ']') deep--; else if (!deep) see(c, i); } };
export const commas = (s) => { const cut = [-1]; walk(s, (c, i) => { if (c === ',') cut.push(i); }); return cut.map((a, i) => s.slice(a + 1, cut[i + 1]).trim()); };
export function guard(selector, inWindow) {
  const s = selector.replaceAll(':scope', ':root'); let from = 0, pseudo = s.length;
  walk(s, (c, i) => { if (/[\s>+~]/.test(c)) from = i + 1; }); if (from >= s.length) throw new Error(`css.mjs: ${selector}`);
  walk(s, (c, i) => { if (i >= from && i < pseudo && c === ':' && (s[i + 1] === ':' || /^:(before|after)\b/.test(s.slice(i)))) pseudo = i; });
  const last = s.slice(from, pseudo); if (/^:root\b/.test(last) || /^(html|body)\b/.test(last)) return s;
  const names = []; walk(last, (c, i) => { if (c === '.' || c === '#') names.push(/^[\w-]+/.exec(last.slice(i + 1))?.[0]); });
  return names.some((n) => n && !inWindow.has(n)) ? s : s.slice(0, pseudo) + OUT + s.slice(pseudo);
}
const rem = (v) => v.replace(/(^|[\s,(*+/-])(-?)(\d*\.?\d+)px\b/g, (all, a, minus, n) => (Number(n) < 4 ? all : `${a}${minus}${Number((Number(n) / 16).toFixed(5))}rem`));

/** @returns {import('postcss').Plugin} */
export const older = () => { let inWindow; return {
  postcssPlugin: 'older',
  Once(root) {
    const file = (root.source?.input.file ?? '').replaceAll('\\', '/'); if (!file.includes('/src/styles/')) return; inWindow ??= words();
    root.walkAtRules('scope', (at) => {
      if (!/^\(:root\)\s+to\s+\(\.app\)$/.test(at.params.trim())) throw at.error(`css.mjs does not know this scope: ${at.params}`);
      at.walkRules((r) => { if (r.parent?.type === 'atrule' && /keyframes$/.test(r.parent.name)) return; if (r.parent?.type === 'rule') throw r.error('css.mjs: no rule inside a rule'); r.selector = commas(r.selector).map((s) => guard(s, inWindow)).join(', '); });
      at.replaceWith(at.nodes);
    });
    root.walkDecls((d) => { if (d.value.includes('px') && !/url\(/.test(d.value)) d.value = rem(d.value); });
  },
}; };
older.postcss = true;
