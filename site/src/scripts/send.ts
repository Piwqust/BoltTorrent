// A phone cannot run the program. Its button hands the link of the download on with the phone's own sheet: to AirDrop, to a mail, to a chat with oneself. Without such a sheet it copies the link.
import { t, to } from '../i18n/t';
import { $, $$, copy } from './util';

export function send() {
  const url = new URL(to('/download/'), location.href).href;
  for (const b of $$('.send')) {
    const word = $('span', b), was = word.textContent; let back = 0;
    b.addEventListener('click', async () => {
      if ('share' in navigator) try { await navigator.share({ title: 'BoltTorrent', url }); return; } catch (e) { if ((e as Error).name === 'AbortError') return; }
      await copy(url); word.textContent = t('The link is copied'); clearTimeout(back); back = window.setTimeout(() => { word.textContent = was; }, 2400);
    });
  }
}
