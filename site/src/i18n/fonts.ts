// The letters of the site: Inter for the text and Inter Display for the large lines, as in the program. Both are cut into parts (scripts/fonts.py), and a browser
// fetches only the parts a page has letters of: the plain ones, the Cyrillic, and the rest of Europe. Chinese is the reader's own system font (--sans in tokens.css).
const cyrillic = 'U+0400-0491,U+2116,U+201E,U+20BD', europe = 'U+00A1-00A8,U+00AA,U+00AC-00AF,U+00B1-00B6,U+00B8-00BA,U+00BC-00D6,U+00D8-017F,U+2009,U+200A,U+2018,U+201A,U+201B,U+2022,U+2030,U+20AC,U+2190,U+2191,U+2193,U+21A9,U+21E7,U+2248,U+2264,U+2265,U+2325,U+232B';
const face = (family: string, file: string, weight: number) => [['', ''], ['cyr-', cyrillic], ['ext-', europe]].map(([part, range]) => `@font-face{font-family:"${family}";font-weight:${weight};font-display:swap;src:url(/fonts/${file}-${part}${weight}.woff2) format("woff2")${range && `;unicode-range:${range}`}}`).join('');

export const faces = [400, 500, 600, 700].map((w) => face('Inter app', 'inter', w)).join('') + [600, 700].map((w) => face('Inter app display', 'inter-display', w)).join('');
/** The files the first screen needs */
export const first = (lang: string) => ['inter-400', 'inter-display-600', ...(lang === 'ru' ? ['inter-cyr-400', 'inter-display-cyr-600'] : [])];
