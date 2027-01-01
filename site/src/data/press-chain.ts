// The quotes that take turns at the top of /press/, in such an order that each has words in common with the one before it: those words stay and only change their places.
import { groups, large, type Said } from './press';

const all: Said[] = [...large.map((s) => ({ ...s, q: s.q || s.lit.join(' ') })), ...groups.flatMap((g) => g.items)];
export const chain = ['jaywcjlove', 'Linwzot', 'rammcodes_', 'lemonrider_', 'hker2021', 'laomaidev', 'clxymox'].map((who) => { const s = all.find((x) => x.who === who); if (!s) throw new Error(`press.ts has nobody called ${who}`); return s; });
// What we add about an article or a video stands in press.ts behind what was said there; on the page the two are kept apart
const OURS = /\s*(Written by an AI, as the page itself says\.|Also written by an AI, and not always kind\.|Half a minute\.|15 minutes\.|One of five open source projects in a minute\.)$/;
const split = (s: Said) => { const m = OURS.exec(s.q); return { ...s, q: m ? s.q.slice(0, m.index) : s.q, note: m?.[1] }; };
const of = (id: string) => groups.find((g) => g.id === id)!.items.map(split);
export const articles = of('articles'), videos = of('videos'), posts = [...large.map((s) => ({ ...s, q: s.q || s.lit.join(' ') })), ...groups.find((g) => g.id === 'posts')!.items];
