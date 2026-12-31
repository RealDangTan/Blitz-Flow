import { call, on, clock, speak } from './lib.js';
import { face, wave } from './face.js';
const box = document.getElementById('box');
let s = { phase: 'idle' }, began = 0, tick, bars = Array(18).fill(0), back;

const dock = (what, x = 0, y = 0) => call('dock', { what, x, y, dpr: devicePixelRatio });
// offsetWidth would round half a pixel of text away
const need = () => { const r = box.getBoundingClientRect(); return [Math.ceil(r.width), Math.ceil(r.height)]; };
const measure = () => dock('size', ...need());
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
function close() { set({ phase: 'idle' }); dock('close'); }
function set(n) {
  clearTimeout(back); clearInterval(tick);
  if (n.phase === 'listening' && s.phase !== 'listening') { began = Date.now(); bars.fill(0); }
  s = n;
  box.replaceChildren(face(s, acts, began));
  if (s.phase === 'listening') { wave(box, bars); tick = setInterval(() => { box.querySelector('.time').textContent = clock((Date.now() - began) / 1000); }, 500); }
  measure();
  // a result is only news for a moment; text nobody received stays until it is copied or closed
  if (s.phase === 'done' || s.phase === 'error') back = setTimeout(() => set({ phase: 'idle' }), s.phase === 'done' ? 4300 : 5300);
}

on('state', v => set(v.own && v.phase === 'done' ? { phase: 'idle' } : v));
on('settings', v => { if (v.ui !== document.documentElement.lang) { speak(v.ui); set(s); } });
on('level', v => {
  bars.push(Math.min(1, Math.sqrt(v) * 2.6)); bars.shift();
  wave(box, bars);
});
on('dock', v => { document.body.dataset.edge = v.edge; requestAnimationFrame(() => box.classList.toggle('out', v.out)); });

// another screen, or another text size in Windows
window.addEventListener('resize', () => { const [w, h] = need(); if (Math.abs(innerWidth - w) > 1 || Math.abs(innerHeight - h) > 1) measure(); });

// and whenever what is inside grows by itself, like the clock
new ResizeObserver(measure).observe(box);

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
