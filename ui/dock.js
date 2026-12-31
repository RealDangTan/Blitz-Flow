import { call, on, clock, speak, move } from './lib.js';
import { face, wave, painter } from './face.js';
const box = document.getElementById('box');
let s = { phase: 'idle' }, began = 0, tick, bars = Array(18).fill(0), back;
let out = false, edge = 'bottom', mid = innerWidth / 2;   // where Rust wants it: `mid` is the middle of the button along its edge
let part, slide;

const dock = (what, x = 0, y = 0) => call('dock', { what, x, y, dpr: devicePixelRatio });
const talk = what => call('talk', { what });

const acts = {
  talk: () => { if (!moved) talk('free'); },
  stop: () => talk('stop'),
  undo: () => { call('undo'); close(); },
  change: () => call('window', { what: 'open' }),
  copy: async () => { await call('copy', { text: s.text, id: s.item }); back = setTimeout(close, 1100); },
  paste: () => call('paste', { id: s.item }),
  close,
};

// ---- place ----

/** Puts the box where it belongs in the window and gives back what it covers. */
function place() {
  // offsetWidth would round half a pixel of text away
  const c = getComputedStyle(box), w = parseFloat(c.width), h = parseFloat(c.height), W = innerWidth, H = innerHeight;
  const along = (size, all) => Math.max(0, Math.min(Math.round((mid - size / 2) * devicePixelRatio) / devicePixelRatio, all - size));
  const [x, y] = { left: [0, along(h, H)], right: [W - w, along(h, H)], top: [along(w, W), 0], bottom: [along(w, W), H - h] }[edge];
  box.style.left = `${x}px`; box.style.top = `${y}px`;
  return { x, y, w, h };
}
const both = (a, b) => { const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y); return { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y }; };
/** Tells Rust which part of the window is there for the eye and the mouse. On the way from one shape to the next that is both of them. */
const { paint, settle } = painter(box, place, (r, moving) => { part = moving ? both(part, r) : r; return call('dock', { what: 'size', ...part, dpr: devicePixelRatio }).catch(() => {}); });

// ---- what it shows ----

function close() { set({ phase: 'idle' }); dock('close'); }
function set(n) {
  clearTimeout(back); clearInterval(tick);
  if (n.phase === 'listening' && s.phase !== 'listening') { began = Date.now(); bars.fill(0); }
  const same = n.phase === s.phase;
  s = n;
  paint(face(s, acts, began), same, out);
  if (s.phase === 'listening') { wave(box, bars); tick = setInterval(() => { box.querySelector('.time').textContent = clock((Date.now() - began) / 1000); }, 500); }
  // a result is only news for a moment, mostly the button leaves with it; text nobody received stays until it is copied or closed
  if (news()) back = setTimeout(() => set({ phase: 'idle' }), s.phase === 'done' ? 4900 : 5900);
}
const news = () => s.phase === 'done' || s.phase === 'error';

on('state', v => set(v.own && v.phase === 'done' ? { phase: 'idle' } : v));
on('settings', v => { if (v.ui !== document.documentElement.lang) { speak(v.ui); set(s); } });
on('level', v => {
  bars.push(Math.min(1, Math.sqrt(v) * 2.6)); bars.shift();
  wave(box, bars);
});

// ---- in and out ----

const AWAY = { bottom: 'translateY(100%)', top: 'translateY(-100%)', left: 'translateX(-100%)', right: 'translateX(100%)' };
on('dock', v => {
  if (v.out) { ({ edge, mid } = v); document.body.dataset.edge = edge; settle(); }
  if (v.out === out) return;
  const c = getComputedStyle(box), half = slide?.playState === 'running' && { transform: c.transform, opacity: c.opacity };
  slide?.cancel();
  out = v.out; box.classList.toggle('out', out);
  const here = { transform: 'none', opacity: 1 }, away = v.fade ? { transform: 'scale(.88)', opacity: 0 } : { transform: AWAY[edge], opacity: 1 };
  if (!out && !v.fade && news()) { clearTimeout(back); back = setTimeout(() => set({ phase: 'idle' }), 230); }
  slide = out ? move(box, [half || away, here], 360, 'cubic-bezier(.22,1.12,.36,1)') : move(box, [half || here, away], v.fade ? 120 : 200, 'cubic-bezier(.5,0,.75,.4)');
});

// another screen, or another text size in Windows; Rust also learns from this what size the window really got
window.addEventListener('resize', settle);
// and whenever what is inside grows by itself, like the clock
new ResizeObserver(settle).observe(box);

// dragging: anywhere on the button or a panel's title
let grab, moved = false;
box.addEventListener('pointerdown', e => {
  moved = false;
  if (e.button === 0 && e.target.closest('.grab') && !e.target.closest('.ib')) grab = { x: e.clientX, y: e.clientY, id: e.pointerId };
});
// on the window: a quick hand leaves the small button before the first move arrives
window.addEventListener('pointermove', e => {
  if (!grab || moved || Math.hypot(e.clientX - grab.x, e.clientY - grab.y) < 5) return;
  moved = true;
  box.setPointerCapture(grab.id);
  dock('drag', grab.x, grab.y);
});
const drop = () => { if (moved && grab) dock('drop'); grab = null; };
window.addEventListener('pointerup', drop);
window.addEventListener('pointercancel', drop);
window.addEventListener('contextmenu', e => e.preventDefault());
Promise.all([call('boot').then(b => speak(b.settings.ui)).catch(() => {}), document.fonts.ready]).then(() => set(s));
