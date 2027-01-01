# How the site looks and moves

Read this before changing a page. The first page and the VPN page are the two that everything else is measured by.

## The idea

The site looks like the program: flat dark cards, rounded corners, Inter, one lemon. **A feature is shown by a block of the program that
works by itself**: it goes through its real states with the program's own words, and buttons under it let the visitor do the same. Nobody
has to read how a thing works, they see it and try it.

The owner has refused, and it must not come back: anything in 3D or isometric, a camera that flies, comic rays, loud light
pages, condensed or serif type, features dressed up as rows of a torrent list, the usual fade-in of every block while one scrolls.

## Colours (`src/styles/tokens.css`)

* The ground is `--bg`, a card `--card`, a block of the program in a card `--blk`, what lies above it `--lift`. They differ by little, and
  a border of one pixel (`--line`, `--line-2`) separates them. No shadows except under what floats.
* `--k` is the lemon of the sign. It says **yours, on, chosen, here**. On lemon stands ink, `--k-ink`. `--tint` is its quiet form, for a pressed
  small button. Two or three lemon things on a screen are enough.
* `--amber` says **it waits**. `--red` says that something is wrong. Nothing else has a colour.
* The site has a dark side only. The drawn window of the program may be in any of its themes.

## Glass

What floats over the page is of glass, and nothing else is: the plate under the head, the menus, the finder, the sheet of a phone, notes that follow the
pointer, a thing that stays at the top while a list goes by under it. `--glass` (small things) or `--glass-2` (large ones) with `--blur` and the rim `--rim`.
A card, a button or a block of the program is never of glass. Who asks the system for less transparency gets solid grounds, all in `tokens.css`.

Depth has one more use: while one reads on, the words of the first screen sink behind what comes up and go out of focus (`sinks` in `base.css`), and a page
that is left goes out of focus before the next comes into it. That is all: nothing else on a page is blurred.

## Every screen

A page is made for a width of 320 px to a 4K screen, a finger and a pointer, Safari 15.4, Chrome 105 and Firefox 121 and everything newer.

* Widths: 1240 (the pages of the head go into a menu), 1100 (cards two in a row), 860, 720 (one column), 380 (the smallest phones). Above 2400 the whole page grows
  (`tokens.css`), so sizes are written in rem or px and become rem (`scripts/css.mjs`).
* A phone cannot run the program: `data-device="phone"` turns the download into "Send it to my computer" (`.send`), and `.only-phone` / `.no-phone` change words.
* A drawn window on a phone is larger than the screen and is moved with a finger (`.pan`); never the whole window shrunk until nobody can read it.
* What can be pressed is 40 px tall for a finger (`@media (pointer: coarse)`), and nothing is shown only to a pointer that hovers.
* A line that may be longer in another language breaks (`.sw` does it by itself), and a card never becomes lower while its story goes on (`steady` in `demo.ts`).
* `node scripts/fits.mjs` after a change of words or layout, with `ru,hu,pt,zh` too.

## Speed

* The first picture needs no script: what is seen at once is in the HTML and comes in by CSS alone. Nothing may move when the scripts arrive: a place that they fill is kept.
* What is further down is got ready when the browser is idle (`calm` in `demo.ts`), and long parts are not laid out until they come near (`content-visibility`).
* Only `transform`, `opacity` and `filter` move. Every clock stands while its card is not seen.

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
