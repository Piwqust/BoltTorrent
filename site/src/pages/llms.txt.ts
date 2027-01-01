import type { APIRoute } from 'astro';
import { sheets, site } from '../data/site';
import { groups } from '../data/features';

// The site in plain words for assistants that answer questions: https://llmstxt.org
export const GET: APIRoute = ({ site: at }) => {
  const url = (to: string) => new URL(to, at).href;
  const text = [`# ${site.name}`, `> ${site.description}`, `Version ${site.version}, ${site.releasedWords}. Free, GPL-3.0-or-later. Windows 10 and 11, macOS 13 or later, Linux, Docker. Source: ${site.repo}`,
    '## Pages', sheets.map((s) => `- [${s.t}](${url(s.href)}): ${s.d}`).join('\n'),
    ...groups.flatMap((g) => [`## ${g.t}`, g.items.map((i) => `- ${i}`).join('\n')])].join('\n\n') + '\n';
  return new Response(text, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
};
