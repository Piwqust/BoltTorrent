// The sixteen themes of the program, read out of its source while the page is built (theme/presets.rs). If a colour is called otherwise one day, the build stops and says so.
import { readFileSync } from 'node:fs';
import path from 'node:path';

const source = readFileSync(path.resolve('..', 'crates/bolttorrent_desktop/src/theme/presets.rs'), 'utf8');
const sets = new Map([...source.matchAll(/const (\w+): Tokens = Tokens \{([\s\S]*?)\n\};/g)].map(([, id, body]) => [id, { ...Object.fromEntries([...body.matchAll(/(\w+): 0x([0-9a-fA-F]{8})\b/g)].map((m) => [m[1], m[2]])), accent: /accent: Some\(\(0x(\w{8}), 0x(\w{8})\)\)/.exec(body)?.slice(1) } as Record<string, string> & { accent?: string[] }]));
const plain = ['bg', 'bg_2', 'raise', 'raise_2', 'raise_3', 'line', 'line_2', 'text', 'text_2', 'text_3', 'faint', 'blue', 'blue_ink', 'green', 'red', 'amber', 'gray', 'surface', 'menu', 'card', 'sel', 'hov'];
export interface Theme { id: string; look: 'tablo' | 'classic'; dark: boolean; name: string; c: Record<string, string> }
export const themes: Theme[] = [...source.matchAll(/key: "([\w-]+)",\s+look: Look::(\w+),\s+dark: (\w+),\s+name: \("([^"]+)", "[^"]+"\),\s+tokens: (\w+),/g)].map(([, id, look, dark, name, set]) => {
  const s = sets.get(set)!, hex = (v?: string) => { if (!v) throw new Error(`theme/presets.rs: a colour of ${set} is gone: look at data/themes.ts`); return `#${v.replace(/ff$/i, '')}`; }, classic = look === 'Classic';
  // in Classic the main button has the accent of the theme or, without one, the colour of the text
  const k = s.accent?.[0] ?? (classic ? s.text : s.green), ink = s.accent?.[1] ?? (classic ? s.bg : s.green_ink);
  return { id, look: classic ? 'classic' : 'tablo', dark: dark === 'true', name, c: { ...Object.fromEntries(plain.map((n) => [n.replace('_', '-'), hex(s[n])])), 'card-2': hex(s.card2), miss: hex(s.piece_miss), k: hex(k), 'k-ink': hex(ink) } };
});
if (themes.length !== 16) throw new Error(`theme/presets.rs has ${themes.length} themes: look at data/themes.ts, and at the words "sixteen themes" on the first page`);
