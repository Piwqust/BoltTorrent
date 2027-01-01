// The picture a link to the site shows (public/og.png, 1200x630): the name, what the program is, and its window, made of the first page itself.
//   npx astro preview & node scripts/og.mjs http://127.0.0.1:4321/
import { chromium } from 'playwright';
import sharp from 'sharp';
const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 2, reducedMotion: 'reduce' });
await page.goto(process.argv[2] ?? 'http://127.0.0.1:4321/', { waitUntil: 'networkidle' });
await page.addStyleTag({ content: `
  html { overflow: hidden !important; } .bar, .end, .skip, main > :not(.hero), .hero .go, .hero .fly { display: none !important; }
  .hero { height: 630px; padding: 0 !important; text-align: left !important; overflow: hidden; } .hero .valley { display: none !important; } .hero > svg { position: absolute; left: 64px; top: 60px; width: 268px; height: auto; fill: #ececee; overflow: visible; } .hero > svg .bolt { fill: #e4f21a; }
  .hero h1 { position: absolute !important; left: 60px; top: 166px; width: 560px; font-size: 98px !important; line-height: .98 !important; letter-spacing: -.045em !important; } .hero h1 > span { display: block !important; white-space: nowrap; }
  .hero .lead { position: absolute !important; left: 64px; top: 486px; width: 520px; margin: 0 !important; font-size: 29px !important; line-height: 1.36 !important; color: #a8a9b0 !important; } .hero .fine { position: absolute !important; left: 64px; top: 9999px; margin: 0 !important; font-size: 21px !important; color: #e4f21a !important; }
  .stage { position: absolute !important; left: 650px; top: 78px; width: 1000px !important; margin: 0 !important; border-radius: 16px !important; } .hero :is(h1, h1 i, .lead, .fine, .stage) { opacity: 1 !important; translate: none !important; transition: none !important; }` });
await page.evaluate(() => {
  const hero = document.querySelector('.hero'); hero.prepend(document.querySelector('.bar-logo svg').cloneNode(true));
  hero.querySelector('h1').innerHTML = '<span>A modern</span><span>torrent</span><span>client</span>'; hero.querySelector('.lead').textContent = 'With a VPN inside, for Windows, Mac and Linux'; hero.querySelector('.fine').textContent = 'Free and open source';
});
await page.waitForTimeout(1200);
await sharp(await page.screenshot()).resize(1200, 630, { kernel: 'lanczos3' }).png({ palette: true, quality: 95 }).toFile('public/og.png');
await browser.close();
