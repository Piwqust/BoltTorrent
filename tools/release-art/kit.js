// Shows one card of the page and tells render.py where its moving parts go.
//   cards.html?card=cover&shots=file:///D:/work
//
// <figure class="win" data-shot="table" data-of="1200" data-box="0,0,1200,760" style="left:…;top:…;width:…">
//   data-of: the width of the photographed window; data-box: the part of it to show, x,y,w,h, both in the window's own
//   pixels. The height follows from the box.
// data-film="stats" instead of data-shot: the same, filled by the film. data-trophy="whale": a trophy, moving (data-still: at rest).
const q = new URLSearchParams(location.search);
const card = document.getElementById(q.get("card") || "") || document.querySelector(".card");
card.classList.add("on");

for (const f of card.querySelectorAll("[data-shot], [data-film]")) {
  const of = Number(f.dataset.of);
  const [x, y, w, h] = f.dataset.box.split(",").map(Number);
  const k = f.getBoundingClientRect().width / w;
  f.style.height = `${h * k}px`;
  if (f.dataset.film) { f.classList.add("hole"); continue; }
  const im = new Image();
  im.src = `${q.get("shots")}/${f.dataset.shot}.png`;
  im.style.width = `${of * k}px`;
  im.style.left = `${-x * k}px`;
  im.style.top = `${-y * k}px`;
  f.append(im);
}

// read back by render.py through --dump-dom, after the page's own script has laid the card out
addEventListener("load", async () => {
  await document.fonts.ready;
  const rect = (el) => {
    const r = el.getBoundingClientRect();
    return [r.left, r.top, r.width, r.height];
  };
  const of = (el) => ({ rect: rect(el), box: el.dataset.box, of: Number(el.dataset.of), radius: parseFloat(getComputedStyle(el).borderRadius) || 0 });
  const out = {
    size: rect(card).slice(2),
    films: [...card.querySelectorAll("[data-film]")].map((e) => ({ film: e.dataset.film, ...of(e) })),
    trophies: [...card.querySelectorAll("[data-trophy]")].map((e) => ({ key: e.dataset.trophy, still: "still" in e.dataset, rect: rect(e) })),
  };
  const s = document.createElement("script");
  s.type = "application/json";
  s.id = "places";
  s.textContent = JSON.stringify(out);
  document.body.append(s);
});
