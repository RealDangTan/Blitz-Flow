import { call, on, h, icon, mark, clock, tr, speak, count } from './lib.js';
const box = document.getElementById('box');
let s = { phase: 'idle' }, began = 0, tick, bars = Array(18).fill(0), back;

const dock = (what, x = 0, y = 0) => call('dock', { what, x, y, dpr: devicePixelRatio });
// offsetWidth would round half a pixel of text away
const need = () => { const r = box.getBoundingClientRect(); return [Math.ceil(r.width), Math.ceil(r.height)]; };
const measure = () => dock('size', ...need());
const talk = what => call('talk', { what });

function view() {
  const app = s.app && s.app !== 'BlitzFlow' ? s.app : '';
  switch (s.phase) {
    case 'listening': {
      const time = h('span', { style: 'font-variant-numeric:tabular-nums;min-width:36px;text-align:right' }, clock((Date.now() - began) / 1000));
      clearInterval(tick);
      tick = setInterval(() => { time.textContent = clock((Date.now() - began) / 1000); }, 500);
      return h('div', { class: 'p' },
        h('div', { class: 'k y grab', style: 'gap:12px', 'aria-label': tr('Listening', 'Đang nghe') }, s.command && icon('write'), h('span', { class: 'wv', id: 'wv' }, bars.map(() => h('i'))), time),
        s.free && h('button', { class: 'k c sq', 'aria-label': tr('Stop and paste', 'Dừng và dán'), onclick: () => talk('stop') }, icon('stop', 26)));
    }
    case 'writing':
      return h('div', { class: 'p' }, h('div', { class: 'k grab' }, mark(20, '#0B2E27', true), s.name || tr('Writing', 'Đang viết')));
    case 'done':
      return h('div', { class: 'p' },
        h('div', { class: 'k grab', title: s.note || '' }, icon(s.note ? 'warn' : 'check'), s.note ? tr('Pasted without AI', 'Dán bản chưa qua AI') : count(s.words)),
        h('button', { class: 'k g', onclick: () => { call('undo'); set({ phase: 'idle' }); dock('close'); } }, tr('Undo', 'Hoàn tác')));
    case 'error':
      return h('div', { class: 'p' }, h('div', { class: 'k c grab', style: 'max-width:290px;white-space:normal;line-height:17px;text-align:left;font-size:14px' }, icon('warn'), s.text),
        s.mic && h('button', { class: 'k g', onclick: () => call('window', { what: 'open' }) }, tr('Change', 'Đổi')));
    case 'loose': {
      const cp = h('button', { class: 'k', onclick: async () => {
        await call('copy', { text: s.text, id: s.item });
        cp.replaceChildren(icon('check'), tr('Copied', 'Đã chép'));
        back = setTimeout(close, 1100);
      } }, icon('copy'), tr('Copy', 'Sao chép'));
      return h('div', { class: 'plate pane' },
        h('header', { class: 'grab' }, h('span', {}, s.why || tr('Couldn’t paste', 'Chưa dán được')), h('button', { class: 'ib', 'aria-label': tr('Close', 'Đóng'), onclick: close }, icon('close', 18))),
        h('p', {}, s.text),
        h('div', { class: 'b' }, cp, h('button', { class: 'k g', onclick: () => call('paste', { id: s.item }) }, tr('Paste here', 'Dán vào đây'))));
    }
    default:
      return h('button', { class: 'k g idle grab', 'aria-label': tr(`Click to talk${app ? ' into ' + app : ''}, drag to move`, `Bấm để nói${app ? ' vào ' + app : ''}, kéo để đổi chỗ`), onclick: () => !moved && talk('free') }, mark(18, '#F3F6EC'));
  }
}
function close() { set({ phase: 'idle' }); dock('close'); }
function set(n) {
  clearTimeout(back); clearInterval(tick);
  if (n.phase === 'listening' && s.phase !== 'listening') { began = Date.now(); bars.fill(0); }
  s = n;
  box.replaceChildren(view());
  measure();
  // a result is only news for a moment; text nobody received stays until it is copied or closed
  if (s.phase === 'done' || s.phase === 'error') back = setTimeout(() => set({ phase: 'idle' }), s.phase === 'done' ? 4300 : 5300);
}

on('state', v => set(v.own && v.phase === 'done' ? { phase: 'idle' } : v));
on('settings', v => { if (v.ui !== document.documentElement.lang) { speak(v.ui); set(s); } });
on('level', v => {
  bars.push(Math.min(1, Math.sqrt(v) * 2.6)); bars.shift();
  document.querySelectorAll('#wv i').forEach((e, i) => { e.style.height = 4 + bars[i] * 24 + 'px'; });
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
