# The BoltTorrent site

Twelve pages and a 404, static, built with [Astro](https://astro.build), plain TypeScript and no UI or animation library. The idea and
the rules of the look are in [DESIGN.md](DESIGN.md): read it before changing a page.

```sh
npm install
npm run dev        # http://localhost:4321
npm run check      # types
npm run build      # dist/, any static host serves it
npm run offline    # offline/, the same pages as single files that open with a double click
npm run words      # after a build: which texts have no translation yet
```

The address the site will live at goes into the build, for the canonical links, the sitemap and the link picture:

```sh
SITE_URL=https://example.org npm run build
```

The site stands at <https://bolttorrent.angleford.co/>, on GitHub Pages. It may also be a folder of a host: `SITE_URL=https://example.org/folder npm run build`. In a page, in
`src/data` and in a style write addresses from the root as always (`/help/`): `astro.config.mjs` puts the folder into the finished files, and stops
if it finds one it does not know. A script that asks for an address itself writes `to('/help/')` or `${base}/trophies/…` (`src/i18n/base.ts`).
The finished site is the branch `gh-pages` of the repository.

## After a release

```sh
node scripts/release.mjs     # version, date, file sizes and checksums into src/data/release.json
node scripts/releases.mjs    # the stories of all versions and their pictures, from docs/releases and CHANGELOG.md
node scripts/pulse.mjs       # the first page: versions, requests and how long they waited, and the stars, from GitHub, into src/data/pulse.json
npm run build && npm run words -- numbers    # texts that are new only by their numbers; read what it prints, then npm run words for the rest
```

The memory on the first page is measured by hand, beside qBittorrent and Transmission, and the requests of qBittorrent and the table of other programs are looked up by hand: `src/data/home.ts` says when and how. Then look at `src/data/home.ts`, `features.ts`, `faq.ts` and `keys.ts`: they are written by hand from the README and the program's page Settings, Shortcuts.
If the program's window has changed, change it in `src/app` too (below).

## Languages

The site is in English, Russian, Portuguese (Brazil), Chinese (simplified) and Hungarian: `/`, `/ru/`, `/pt/`, `/zh/`, `/hu/`. **Pages, data and scripts
are written once, in English.** While a page is built for another language, `src/middleware.ts` takes each text of it, looks it up in `src/i18n/<lang>.json`
by the English text itself and puts the translation in its place. A text without a translation stays in English and the build goes on.

* In a page or in `src/data` just write the text. In a script give it to `t()`: `t('{n} peer | {n} peers', { n })`; a text of a list that a script shows
  later is marked with `w('…')`.
* Tags inside a text are numbers in the book: `Read <a href="…">this</a>.` is `Read <1>this</1>.` Forms of the plural are separated by ` | `, as many
  as the language has. `"@/help/ Open"` is a translation for one page only.
* After changing texts: `npm run build`, `npm run words` (what is missing), `npm run words -- todo ru work/ru` (writes it out for a translator),
  `npm run words -- take ru work/ru` (takes the lines back and checks tags and values), `npm run words -- tidy` (throws away what is not used any more).
* Sizes, dates and figure numbers are turned by rules in `src/i18n/auto.ts`.
* The drawn window is Russian on the Russian pages, in the program's own words
  (`src/app/russian.json` and the rules in `russian.ts`), and English everywhere else. Parts of it are named by CSS
  selectors (`features-figs.ts`, `features-parts.ts`), so they are found in both languages.
* `src/i18n/fonts.ts` holds the faces of Inter for all languages, each with the letters it has, so that a browser takes only what a page needs; `scripts/fonts.py` cuts them
  out of the program's Inter. Chinese is set in the font of the reader's system.
* A new language: a line in `src/i18n/langs.ts` and `astro.config.mjs`, an empty `src/i18n/<lang>.json`, its book.

## Where things are

```
src/data/       every fact the pages show
src/layouts/    Sheet.astro: head, foot, finder
src/components/ parts of pages: small pictures that move (Sign), living scenes that more than one page has, the end of a page
src/app/        the program's window, drawn in HTML and CSS: see src/app/README.md
src/draw/       the sign of BoltTorrent as numbers, for the page Brand
src/scripts/    core.ts is on every page, demo.ts makes cards live; one file or folder for each page
src/i18n/       the languages: the books, the rules, t() for scripts
src/styles/     tokens.css, base.css and parts.css for all, demo.css and signs.css for living cards, one file for each page (always loaded last: astro.config.mjs puts the styles in order)
```

## Pictures

* The pages show no screenshot of the window: `<Window view="files" />` draws it. `scripts/shots.mjs` turns raw pictures of the real window (demo data, taken
  off screen by `tools/gpui-shots.ps1`) into the ones `scripts/window-check.mjs` lays the drawing over, to see where they part. They stay outside the site.
* `scripts/window-names.mjs` looks for class names that the window and the pages both use.
* `scripts/trophies.mjs` copies the awards that are no secret out of the program and draws a still of each.
* `scripts/og.mjs` takes `public/og.png`, the picture a link to the site shows.
* `scripts/look.mjs` photographs a page at chosen places, for a check by eye.
* `scripts/fits.mjs` opens the built site in eighteen sizes, from an iPhone SE to a 4K screen, and names what is cut off, runs out of the screen or is too small for a finger.
* `scripts/css.mjs` is part of the build: it turns the styles into what Safari 15.4, Chrome 105 and Firefox 121 understand (`@scope` is written out, px become rem).

## What is not ours

| | where | licence |
|---|---|---|
| Inter and Inter Display, only the letters the site needs | `public/fonts/inter-*.woff2` | SIL Open Font License 1.1, `public/fonts/OFL-Inter.txt` |
| with icons, as the program has them | the sprite `/window/icons.svg` | MIT, `public/licences/with-icons.txt` |
| lottie-web, plays the awards | bundled into the scripts | MIT, `public/licences/lottie-web.txt` |
