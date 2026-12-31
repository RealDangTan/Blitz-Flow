import { h, icon, mark, clock, tr, count } from './lib.js';

/** What the button at the screen edge shows in each state. The introduction draws the same one, so the two never differ.
 *  `act` holds what the presses do, `began` is when listening began. */
export function face(s, act, began) {
  const app = s.app && s.app !== 'BlitzFlow' ? s.app : '';
  switch (s.phase) {
    case 'listening':
      return h('div', { class: 'p' },
        h('div', { class: 'k y grab', style: 'gap:12px', 'aria-label': tr('Listening', 'Đang nghe') }, s.command && icon('write'), h('span', { class: 'wv' }, Array.from({ length: 18 }, () => h('i'))), h('span', { class: 'time' }, clock((Date.now() - began) / 1000))),
        s.free && h('button', { class: 'k c sq', 'aria-label': tr('Stop and paste', 'Dừng và dán'), onclick: act.stop }, icon('stop', 26)));
    case 'writing':
      return h('div', { class: 'p' }, h('div', { class: 'k grab' }, mark(20, '#0B2E27', true), s.name || tr('Writing', 'Đang viết')));
    case 'done':
      return h('div', { class: 'p' },
        h('div', { class: 'k grab', title: s.note || '' }, icon(s.note ? 'warn' : 'check'), s.note ? s.local ? tr('Recognized on this device', 'Đã nhận dạng trên máy') : tr('Pasted without AI', 'Dán bản chưa qua AI') : count(s.words)),
        h('button', { class: 'k g', onclick: act.undo }, tr('Undo', 'Hoàn tác')));
    case 'error':
      return h('div', { class: 'p' }, h('div', { class: 'k c grab', style: 'max-width:290px;height:auto;min-height:42px;padding:5px 14px;white-space:normal;line-height:17px;text-align:left;font-size:14px' }, icon('warn'), s.text),
        s.mic && h('button', { class: 'k g', onclick: act.change }, tr('Change', 'Đổi')));
    case 'loose': {
      const copy = h('button', { class: 'k', onclick: async () => { await act.copy(); copy.replaceChildren(icon('check'), tr('Copied', 'Đã chép')); } }, icon('copy'), tr('Copy', 'Sao chép'));
      return h('div', { class: 'plate pane' },
        h('header', { class: 'grab' }, h('span', {}, s.why || tr('Couldn’t paste', 'Chưa dán được')), h('button', { class: 'ib', 'aria-label': tr('Close', 'Đóng'), onclick: act.close }, icon('close', 18))),
        h('p', {}, s.text),
        h('div', { class: 'b' }, copy, h('button', { class: 'k g', onclick: act.paste }, tr('Paste here', 'Dán vào đây'))));
    }
    default:
      return h('button', { class: 'k g idle grab', 'aria-label': tr(`Click to talk${app ? ' into ' + app : ''}, drag to move`, `Bấm để nói${app ? ' vào ' + app : ''}, kéo để đổi chỗ`), onclick: act.talk }, mark(18, '#F3F6EC'));
  }
}
/** Draws the last loudness values, 0 to 1, into the wave of `box`. */
export const wave = (box, bars) => box.querySelectorAll('.wv i').forEach((e, i) => { e.style.height = 4 + bars[i] * 24 + 'px'; });
