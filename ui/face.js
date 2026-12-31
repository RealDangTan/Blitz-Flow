import { h, icon, mark, clock, tr, count, move, still, SPRING } from './lib.js';

/** What the button at the screen edge shows in each state: the main key or panel, then the keys beside it. The introduction
 *  draws the same one, so the two never differ. `act` holds what the presses do, `began` is when listening began. */
export function face(s, act, began) {
  const app = s.app && s.app !== 'BlitzFlow' ? s.app : '';
  const key = (cls, kids, a = {}) => h(a.onclick ? 'button' : 'div', { ...a, class: `k ${cls} grab` }, h('span', { class: 'face' }, kids)), row = (...kids) => h('div', { class: 'p' }, kids);
  switch (s.phase) {
    case 'listening':
      return row(key('y', [s.command && icon('write'), h('span', { class: 'wv' }, Array.from({ length: 18 }, () => h('i'))), h('span', { class: 'time' }, clock((Date.now() - began) / 1000))], { 'aria-label': tr('Listening', 'Đang nghe') }),
        s.free && h('button', { class: 'k c sq', 'aria-label': tr('Stop and paste', 'Dừng và dán'), onclick: act.stop }, icon('stop', 26)));
    case 'writing':
      return row(key('', [mark(20, '#0B2E27', true), s.name || tr('Writing', 'Đang viết')]));
    case 'done':
      return row(key('', [icon(s.note ? 'warn' : 'check'), s.note ? s.local ? tr('Recognized on this device', 'Đã nhận dạng trên máy') : tr('Pasted without AI', 'Dán bản chưa qua AI') : count(s.words)], { title: s.note || '' }),
        h('button', { class: 'k g', onclick: act.undo }, tr('Undo', 'Hoàn tác')));
    case 'error':
      return row(key('c long', [icon('warn'), h('span', { style: 'min-width:0' }, s.text)]),
        s.mic && h('button', { class: 'k g', onclick: act.change }, tr('Change', 'Đổi')));
    case 'loose': {
      const copy = h('button', { class: 'k', onclick: async () => { await act.copy(); copy.replaceChildren(icon('check'), tr('Copied', 'Đã chép')); } }, icon('copy'), tr('Copy', 'Sao chép'));
      return row(h('div', { class: 'plate pane' }, h('div', { class: 'face' },
        h('header', { class: 'grab' }, h('span', {}, s.why || tr('Couldn’t paste', 'Chưa dán được')), h('button', { class: 'ib', 'aria-label': tr('Close', 'Đóng'), onclick: act.close }, icon('close', 18))),
        h('p', {}, s.text),
        h('div', { class: 'b' }, copy, h('button', { class: 'k g', onclick: act.paste }, tr('Paste here', 'Dán vào đây'))))));
    }
    default:
      return row(key('g idle', mark(18, '#F3F6EC'), { 'aria-label': tr(`Click to talk${app ? ' into ' + app : ''}, drag to move`, `Bấm để nói${app ? ' vào ' + app : ''}, kéo để đổi chỗ`), onclick: act.talk }));
  }
}
/** Draws the last loudness values, 0 to 1, into the wave of `box`. */
export const wave = (box, bars) => box.querySelectorAll('.wv i').forEach((e, i) => { e.style.height = 4 + bars[i] * 24 + 'px'; });

/** Puts faces into `box`. The key that is there turns into the next one: same place, new shape, new face.
 *  `place` puts the box where it belongs; `report` hears of it before anything moves, with true while something will, and again when all stands still. */
export function painter(box, place = () => {}, report = async () => {}) {
  let main, turn = 0, running = [], busy = false;
  const settle = () => { const r = place(); if (!busy) report(r, false); };
  /** `same`: only something small has changed. `seen`: somebody is looking. */
  const paint = async (row, same, seen) => {
    const old = main, rows = old ? [old, ...old.closest('.p').children].filter(e => !e.matches('.slot,.ghost')) : [];
    const was = rows.map(e => e.getBoundingClientRect()), wide = old?.querySelector('.face').getBoundingClientRect().width, my = ++turn;
    running.forEach(a => a.cancel()); running = []; busy = false;
    const [m, ...beside] = row.children, slot = h('div', { class: 'slot' });
    main = m; m.replaceWith(slot); slot.append(m);
    box.replaceChildren(row);
    const now = place();
    if (!seen || !old || still.matches) return report(now, false);

    busy = true;
    const o = slot.getBoundingClientRect(), to = m.getBoundingClientRect(), f = m.querySelector('.face');
    const at = r => ({ left: `${r.left - o.left}px`, top: `${r.top - o.top}px`, width: `${r.width}px`, height: `${r.height}px` });
    f.style.width = `${f.getBoundingClientRect().width}px`;
    slot.style.cssText = `width:${o.width}px;height:${o.height}px`;
    m.classList.add('mo');
    const shape = [at(was[0]), at(to)], go = (...a) => running.push(move(...a));
    go(m, shape, 340, SPRING);
    if (!same) {
      go(f, [{ opacity: 0 }, { opacity: 1 }], 190, 'ease-out', { delay: 60, fill: 'backwards' });
      // the old ones fade on top of it
      rows.forEach((e, n) => {
        Object.assign(e.style, at(was[n])); e.classList.add('mo', 'ghost'); slot.append(e);
        if (!n) { old.querySelector('.face').style.width = `${wide}px`; go(e, shape, 340, SPRING); }
        go(e, [{ opacity: 1 }, { opacity: 0 }], n ? 110 : 150, 'ease-out', { fill: 'forwards' });
      });
    }
    beside.forEach(e => go(e, [{ opacity: 0, transform: 'translateX(-18px) scale(.75)' }, { opacity: 1, transform: 'none' }], 280, SPRING, { delay: 70, fill: 'backwards' }));
    // nothing may start before there is room for it
    running.forEach(a => { a.pause(); a.finished.catch(() => {}); });
    await report(now, true);
    if (my !== turn) return;
    running.forEach(a => a.play());
    await Promise.all(running.map(a => a.finished)).catch(() => {});
    if (my !== turn) return;
    slot.querySelectorAll('.ghost').forEach(e => e.remove());
    slot.style.cssText = f.style.width = ''; m.classList.remove('mo');
    busy = false; settle();
  };
  return { paint, settle };
}
