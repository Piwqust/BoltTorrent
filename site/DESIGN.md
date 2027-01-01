# How the site looks and moves

Read this before changing a page. The first page and the VPN page are the two that everything else is measured by.

## The idea

The site looks like the program: flat dark cards, rounded corners, Inter, one lemon. **A feature is shown by a block of the program that
works by itself**: it goes through its real states with the program's own words, and buttons under it let the visitor do the same. Nobody
has to read how a thing works, they see it and try it.

The owner has refused, and it must not come back: anything in 3D or isometric, a camera that flies, dark glass, comic rays, loud light
pages, condensed or serif type, features dressed up as rows of a torrent list, the usual fade-in of every block while one scrolls.

## Colours (`src/styles/tokens.css`)

* The ground is `--bg`, a card `--card`, a block of the program in a card `--blk`, what lies above it `--lift`. They differ by little, and
  a border of one pixel (`--line`, `--line-2`) separates them. No shadows except under what floats.
* `--k` is the lemon of the sign. It says **yours, on, chosen, here**. On lemon stands ink, `--k-ink`. `--tint` is its quiet form, for a pressed
  small button. Two or three lemon things on a screen are enough.
* `--amber` says **it waits**. `--red` says that something is wrong. Nothing else has a colour.
* The site has a dark side only. The drawn window of the program may be in any of its themes.

## Type

Inter for text, Inter Display for headings and large figures, tight (`-.034em` for h2). `h1` and `h2` are large and short: three to seven words that say
what is so. Text is 17 to 18 px, never below 15 px, and `--text-2` at the darkest where it has to be read. Figures that change have
`tabular-nums` (`.num`).

## How a page is built

| Part | What it is |
| --- | --- |
| `.intro.mid.wrap` | The first screen: `h1`, one sentence `.lead`, and right below it the thing itself, already at work |
| `section.part` | A section. Space alone separates it from the next |
| `.mid` / `.top2` / `.faq` / `.split` | A heading in the middle; on the left with its words on the right; on the left and staying while the list goes by (`.stays`); words on one side and a thing on the other |
| `.cards` with `.c3` … `.c12` | A grid of twelve columns with cards `.fc` in it |
| `.fc` | A card: `h3`, one or two sentences, a `.blk` in which it happens, `.foot` with `.say` (what is going on) and `.steps` (buttons) |
| `.three`, `.rest` with `.it` | A small picture that moves (`Sign.astro`), a name and a line |
| `.facts`, `.folds`, `.term`, `.field`, `.seg`, `.steps`, `.btn` (`.k` lemon, `.w` white, `.l` large) | A list of facts, questions, commands, a field, one of several, small choices, buttons |
| `Last.astro` | The end of every page: a few large words, the download of the visitor's own system, one page worth reading next |

Sections differ from each other: a large scene, then a pair of cards, then a list, then something that can be dragged. Three grids of the same
cards in a row are a mistake. A page has no more than one line of small print per section and no labels above headings.

Class names are shared by the whole page: look in `base.css`, `parts.css`, `demo.css` before taking one. A word that several parts might want ends
with an underscore (`.ok_`, `.tip_`). Styles of a page go into its own file, inside `@scope (:root) to (.app)`, so that they stop at the drawn window.

## Motion (`src/scripts/demo.ts`)

* A living card is `demo(card, (d, card) => ({ auto, go, frame, still, rest }))`. `auto` is the whole story, again and again; `go(k)` is what a button
  `[data-go]` does, and after a press the card waits before it goes on by itself; `frame(dt)` draws; `still` is how it stands when the system asks for
  less motion. Its clock stands while it is not seen.
* One thing moves at a time, and it is the thing that the heading speaks of. What changes its words does it with `swap`, a number rolls with `roll` or
  a `Spring`, a speed is columns (`Lane`), a hand that shows the way is `Hand`.
* Ease out with `--out`; things that are held or thrown have springs. A press answers at once, the longest change of a state takes about half a second,
  a story 6 to 16 seconds. Every story ends where it can begin again without a jump.
* The light of the lemon spreads **from the thing that was pressed** (a circle from the button, from the sample of a theme, from the shield).
* A signature of each page is one scene that only it has. Do not use the scene of another page with other words.
* With `prefers-reduced-motion` everything is there and nothing moves.

## Words

Plain English, short sentences, no jokes at the cost of clearness, no superlatives. Each claim is true and has been measured or read in the source;
never "fastest", never "the only one", and other programs are named without scorn. What the program says stands in the program's own words.
No dash where a comma or a colon does. Every text is written once, in English, and translated by the books in `src/i18n` (see README.md): keep texts
whole, never glue sentences together from pieces.
