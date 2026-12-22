// The live demo: the phone panel moves a cursor over real Moorline screens; clicking the rail opens that page.
const $ = s => document.querySelector(s);
const pc = $('#pc'), shot = $('#shot'), cursor = $('#cursor'), pad = $('#pad'), vol = $('#vol'), hud = $('#hud'), state = $('#state');
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
// Rail order and geometry in the 1120x700 screenshots: x 6-70, first item at y 8, 58 apart, 56 tall.
const RAIL = ['today', 'goz', 'transfer', 'clipboard', 'remote', 'display', 'camera', 'sound'];
const title = p => p === 'goz' ? 'Göz' : p[0].toUpperCase() + p.slice(1);
const root = document.documentElement, finger = $('#finger');
const src = p => `img/${p}-${root.dataset.theme}.webp`;
let x = 330, y = 260, page = 'today', timer, touched = false;   // x, y in screenshot pixels

const scale = () => shot.getBoundingClientRect().width / 1120;
function draw() {
  const k = scale(), b = pc.getBoundingClientRect();
  x = Math.max(0, Math.min(x, b.width / k - 14));
  y = Math.max(0, Math.min(y, b.height / k - 20));
  cursor.style.transform = `translate(${x * k}px,${y * k}px)`;
  finger.style.transform = `translate(${(.15 + .7 * x / 1120) * pad.clientWidth}px,${(.15 + .7 * y / 700) * pad.clientHeight}px)`;
}
async function show() {
  const im = new Image(), want = src(page);
  im.src = want;
  try { await im.decode(); } catch { /* the <img> below shows whatever arrives */ }
  if (src(page) !== want) return;
  shot.src = want;
  shot.classList.remove('new'); void shot.offsetWidth; shot.classList.add('new');
}
async function open(p) {
  if (p !== page) { page = p; await show(); }
  if (page !== p) return;
  shot.alt = `Moorline on Windows, ${title(p)} page`;
  state.textContent = `${title(p)} is open`;
  document.querySelectorAll('.pages button').forEach(b => b.setAttribute('aria-pressed', b.dataset.p === p));
}
function click() {
  cursor.classList.add('tap');
  setTimeout(() => cursor.classList.remove('tap'), 160);
  const i = Math.floor((y - 8) / 58);
  if (x <= 74 && i >= 0 && i < RAIL.length) open(RAIL[i]);
}
function glide(tx, ty, ms) {
  if (calm) { x = tx; y = ty; draw(); return Promise.resolve(true); }
  const sx = x, sy = y, t0 = performance.now(), id = glide.id = {};
  return new Promise(done => requestAnimationFrame(function step(t) {
    if (glide.id !== id) return done(false);
    const p = Math.min(1, Math.max(0, (t - t0) / ms)), e = 1 - (1 - p) ** 3;
    x = sx + (tx - sx) * e; y = sy + (ty - sy) * e; draw();
    p < 1 ? requestAnimationFrame(step) : done(true);
  }));
}
const goTo = async (p, ms = 420) => { if (await glide(40, 8 + RAIL.indexOf(p) * 58 + 24, ms)) click(); };
const take = () => { touched = true; glide.id = null; finger.classList.remove('on'); };

let last = null, moved = 0;
pad.addEventListener('pointerdown', e => { take(); pad.setPointerCapture(e.pointerId); last = [e.clientX, e.clientY]; moved = 0; });
pad.addEventListener('pointermove', e => {
  if (!last) return;
  const dx = e.clientX - last[0], dy = e.clientY - last[1], k = 1.6 / scale();   // 1.6: the app's own touchpad gain
  last = [e.clientX, e.clientY]; moved += Math.abs(dx) + Math.abs(dy);
  x += dx * k; y += dy * k; draw();
});
pad.addEventListener('pointerup', () => { if (last && moved < 6) click(); last = null; });
pad.addEventListener('pointercancel', () => { last = null; });
pad.addEventListener('keydown', e => {
  const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
  if (d) { take(); x += d[0] * 29; y += d[1] * 29; draw(); }
  else if (e.key === 'Enter' || e.key === ' ') { take(); click(); }
  else return;
  e.preventDefault();
});
document.querySelectorAll('.pages button').forEach(b => {
  b.setAttribute('aria-pressed', 'false');
  b.addEventListener('click', () => { take(); goTo(b.dataset.p); });
});
function volume() {
  hud.querySelector('b').style.transform = `scaleX(${vol.value / 100})`;
  vol.style.setProperty('--v', vol.value + '%');
  hud.querySelector('em').textContent = vol.value;
  hud.classList.add('on');
  clearTimeout(timer);
  timer = setTimeout(() => hud.classList.remove('on'), 1200);
}
vol.addEventListener('input', () => { take(); volume(); });
addEventListener('resize', draw);
shot.complete ? draw() : shot.addEventListener('load', draw, { once: true });

// ---------- theme ----------
const themeBtn = $('#theme');
function theme(t) {
  root.dataset.theme = t;
  themeBtn.setAttribute('aria-pressed', t === 'dark');
  shot.previousElementSibling?.remove();   // the <source> only served the first paint
  if (!shot.currentSrc.endsWith(src(page))) show();
}
themeBtn.addEventListener('click', () => {
  const t = root.dataset.theme === 'dark' ? 'light' : 'dark';
  try { localStorage.theme = t; } catch { /* private mode: lasts for this visit */ }
  theme(t);
});
theme(root.dataset.theme);

// ---------- rope ----------
const lerp = (a, b, t) => a + (b - a) * t;
const strands = d => `<path class="a" d="${d}"/><path class="b" d="${d}"/>`;
/** Hangs a rope inside `box` from one element to another: side by side it sags, stacked it drops. */
function hang(box, from, to) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('class', 'rope'); svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = strands('');
  box.prepend(svg);
  let a, b, c;
  const at = t => [lerp(lerp(a[0], c[0], t), lerp(c[0], b[0], t), t), lerp(lerp(a[1], c[1], t), lerp(c[1], b[1], t), t)];
  const put = d => svg.childNodes.forEach(p => p.setAttribute('d', d));
  const o = {
    at,
    /** pull: extra weight in px; wave: sideways offset for a point 0..1 */
    draw(pull = 0, wave) {
      const w = svg.getBoundingClientRect(), f = from.getBoundingClientRect(), t = to.getBoundingClientRect();
      const stacked = f.bottom <= t.top || t.bottom <= f.top;
      if (stacked) {
        const [u, v] = f.top < t.top ? [f, t] : [t, f];
        a = [u.left + u.width / 2 - w.left, u.bottom - w.top - 6]; b = [v.left + v.width / 2 - w.left, v.top - w.top + 6];
        c = [(a[0] + b[0]) / 2 + 26 + pull, (a[1] + b[1]) / 2];
        if (u !== f) [a, b] = [b, a];
      } else {
        const right = f.left < t.left;
        a = [(right ? f.right - 6 : f.left + 6) - w.left, f.top + f.height * .46 - w.top];
        b = [(right ? t.left + 6 : t.right - 6) - w.left, t.top + t.height * .46 - w.top];
        c = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + Math.abs(b[0] - a[0]) * .28 + pull];
      }
      if (!wave) return put(`M${a}Q${c} ${b}`);
      let d = '';
      for (let i = 0; i <= 64; i++) {
        const t = i / 64, p = at(t);
        p[stacked ? 0 : 1] += wave(t);
        d += (i ? 'L' : 'M') + p[0].toFixed(1) + ' ' + p[1].toFixed(1);
      }
      put(d);
    }
  };
  o.draw();
  new ResizeObserver(() => o.draw()).observe(box);
  for (const e of ['animationend', 'transitionend']) box.addEventListener(e, () => { if (!box.dataset.play) o.draw(); });   // after the entrance moves
  return o;
}
hang($('#demo'), $('#demo .iph'), $('#demo .pc'));
hang($('#two'), $('#two').children[0], $('#two').children[1]);

// The long rope: ties one scene to the next and ends on the bollard. Uncovered from above as the page scrolls.
const tow = $('#tow'), stops = [...document.querySelectorAll('[data-tow]')];
function layTow() {
  const m = tow.parentElement.getBoundingClientRect(), y0 = m.top;
  let d = '';
  for (let i = 1; i < stops.length; i++) {
    const p = stops[i - 1].getBoundingClientRect(), n = stops[i].getBoundingClientRect();
    // panels that have not entered yet still sit 24px low
    const shift = el => el.classList.contains('in') && !el.classList.contains('seen') && !calm ? 24 : 0;
    const ax = p.left + p.width * stops[i - 1].dataset.tow.split(' ')[1] - m.left, ay = p.bottom - y0 - shift(stops[i - 1]) - 8;
    const bx = n.left + n.width * stops[i].dataset.tow.split(' ')[0] - m.left, by = n.top - y0 - shift(stops[i]) + 8, h = (by - ay) * .62;
    d += `M${ax} ${ay}C${ax} ${ay + h} ${bx} ${by - h} ${bx} ${by}`;
  }
  tow.style.height = m.height + 'px';
  tow.innerHTML = strands(d);
  pay();
}
let front = 0;
function pay() {
  front = Math.max(front, innerHeight * .8 - tow.parentElement.getBoundingClientRect().top);
  tow.style.clipPath = calm ? 'none' : `inset(0 0 calc(100% - ${front}px) 0)`;
}
addEventListener('scroll', pay, { passive: true });
new ResizeObserver(layTow).observe(tow.parentElement);

// ---------- scenes: each loops only while it is on screen ----------
const wait = ms => new Promise(r => setTimeout(r, ms));
const frames = (ms, f) => new Promise(done => {
  let t0;
  requestAnimationFrame(function step(t) { t0 ??= t; const p = Math.min(1, (t - t0) / ms); f(p); p < 1 ? requestAnimationFrame(step) : done(); });
});
/** Sends the scene's chip along its rope; the rope gives under it. */
const send = (el, rope, ms, f = () => {}) => {
  const chip = el.querySelector('.chip');
  return frames(ms, p => {
    const e = p < .5 ? 2 * p * p : 1 - 2 * (1 - p) ** 2;
    rope.draw(Math.sin(Math.PI * e) * 34);
    const [cx, cy] = rope.at(e);
    chip.style.transform = `translate(${cx}px,${cy}px)`;
    f(e);
  });
};
const play = {
  async transfer(el, rope, s) {
    const bar = el.querySelector('.prog i'), pct = $('#pct');
    const set = p => { bar.style.setProperty('--p', p); pct.textContent = Math.round(p * 100) + '%'; };
    set(0); s(''); await wait(900);
    s('tap'); await wait(220);
    s('go'); await send(el, rope, 2100, set);
    s('got'); await wait(2600);
  },
  async remote(el, rope, s) {
    s('playing'); await wait(900);
    s('playing hud'); await wait(120);
    s('playing hud loud'); await wait(1500);
    s('playing loud'); await wait(500);
    s('loud k-play'); await wait(260);
    s('loud'); await wait(1100);
    s('loud k-lock'); await wait(260);
    s('loud locked'); await wait(2200);
  },
  async clip(el, rope, s) {
    s(''); await wait(900);
    s('sel'); await wait(450);
    s('sel pop'); await wait(700);
    s('sel pop tap'); await wait(220);
    s('go'); await send(el, rope, 1300);
    s(''); await wait(450);
    s('key'); await wait(200);
    s('key got'); await wait(180);
    s('got'); await wait(2600);
  },
  async sound(el, rope, s) {
    s('playing');
    const cones = el.querySelectorAll('.cone');
    await frames(4000, p => {
      const t = p * 4;                                   // seconds; every rate below repeats in 4 s, so the loop has no seam
      const beat = Math.abs(Math.sin(Math.PI * 2 * t)) ** 6;
      rope.draw(0, u => Math.sin(Math.PI * u) * (7 + 9 * beat) * Math.sin(2 * Math.PI * (3 * u - 2 * t)));
      cones[1].style.setProperty('--b', beat.toFixed(3));
      cones[0].style.setProperty('--b', (Math.abs(Math.sin(Math.PI * 4 * t)) * .5).toFixed(3));
    });
  },
  async goz(el, rope, s) {
    const w = el.querySelectorAll('.w');
    w.forEach(x => x.classList.remove('on'));
    s(''); await wait(800);
    s('tap'); await wait(220);
    s('go'); await send(el, rope, 1300);
    s('typing');
    for (const x of w) { x.classList.add('on'); await wait(85); }
    await wait(3000);
  },
  async display(el, rope, s) { s(''); await wait(1800); s('over'); await wait(2600); }
};
document.querySelectorAll('.scene').forEach(el => {
  const id = el.dataset.play, to = el.querySelector('.win,.mon,.spk'), rope = id === 'display' ? null : hang(el, el.querySelector('.iph'), to);
  if (calm) return;                                      // the markup already holds the finished state
  let on = false, busy = false;
  const loop = async () => {
    if (busy) return;
    busy = true;
    while (on) await play[id](el, rope, s => { el.dataset.s = s; });
    busy = false;
  };
  new IntersectionObserver(([e]) => { on = e.isIntersecting; loop(); }, { threshold: .3 }).observe(el);
});

// ---------- the hero shows itself until the visitor takes over ----------
let heroOn = true;
new IntersectionObserver(([e]) => { heroOn = e.isIntersecting; }, { threshold: .2 }).observe($('#demo'));
if (!calm) (async () => {
  await wait(1300);
  const steps = [() => goTo('transfer', 1300), () => goTo('clipboard', 900),
    async () => { const a = +vol.value, b = a > 60 ? 42 : 76; await frames(900, p => { if (!touched) { vol.value = lerp(a, b, p); volume(); } }); },
    () => goTo('sound', 1100), () => glide(560, 330, 900), () => goTo('today', 1100)];
  for (let i = 0; !touched; i = (i + 1) % steps.length) {
    while (!heroOn && !touched) await wait(400);
    if (touched) break;
    finger.classList.add('on');
    await steps[i]();
    finger.classList.remove('on');
    await wait(2300);
  }
})();

const seen = new IntersectionObserver(es => es.forEach(e => {
  if (e.isIntersecting) { e.target.classList.add('seen'); seen.unobserve(e.target); }
}), { rootMargin: '0px 0px -8% 0px' });
document.querySelectorAll('.in').forEach(el => {
  el.style.setProperty('--d', [...el.parentElement.children].filter(c => c.classList.contains('in')).indexOf(el) * 80 + 'ms');
  seen.observe(el);
});
