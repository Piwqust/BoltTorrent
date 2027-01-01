// One trophy at a time comes to life in each part of the page: the still picture stays below until the film is there.
import type { AnimationItem } from 'lottie-web';
import { $, still } from '../util';

export class Player {
  private at?: { box: HTMLElement; id: string; film: AnimationItem }; private turn = 0;
  /** Plays it in the box; once, and then the still one stands there again, or again and again */
  async play(box: HTMLElement, id: string, loop = false) {
    if (still.matches) return; const mine = ++this.turn, { trophy } = await import('../trophy'); if (mine !== this.turn) return; const d = document.createElement('div'); d.className = 'moving'; let film: AnimationItem; try { film = await trophy(d, id, { autoplay: false }); } catch { return; } /* Safari before 16.4 cannot unpack it: the still picture stays */ if (mine !== this.turn) { film.destroy(); return; }
    this.drop(); box.append(d); box.classList.add('live'); this.at = { box, id, film }; film.loop = loop; film.goToAndPlay(0, true); if (!loop) film.addEventListener('complete', () => { if (this.at?.film === film) this.drop(); });
  }
  /** Stands still while nobody sees it */
  rest(on: boolean) { if (on) this.at?.film.pause(); else this.at?.film.play(); }
  get id() { return this.at?.id; }
  stop() { this.turn++; this.drop(); }
  private drop() { const a = this.at; if (!a) return; this.at = undefined; a.film.destroy(); a.box.classList.remove('live'); $('.moving', a.box)?.remove(); }
}
