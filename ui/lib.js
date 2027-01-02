// Small helpers shared by the app window and the dock.
const T = window.__TAURI__;
export const call = (name, args = {}) => T.core.invoke(name, args);
export const on = (name, f) => T.event.listen(name, e => f(e.payload));

let vi = false;
/** What people read is in English or Vietnamese. Both texts stand side by side where they are used, so neither is forgotten. */
export const tr = (en, viet) => vi ? viet : en;
/** Takes the language from the settings, "en" or "vi". */
export function speak(ui) { vi = ui === 'vi'; document.documentElement.lang = ui; }

/** h('button', {class, onclick}, child, ...) builds an element. Text is always text, never markup. */
export function h(tag, a = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(a)) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value' || k === 'checked') e[k] = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...kids.flat(3).filter(x => x != null && x !== false));
  return e;
}

/** Some people get sick from things that move and tell their system so. */
export const still = matchMedia('(prefers-reduced-motion:reduce)');
export const EASE = 'cubic-bezier(.2,.8,.2,1)', SPRING = 'cubic-bezier(.3,1.28,.5,1)';
/** Moves an element through `frames` in `ms`. Gives back nothing when nothing may move. */
export const move = (e, frames, ms, easing = EASE, more = {}) => still.matches ? null : e.animate(frames, { duration: ms, easing, ...more });
export const pause = ms => new Promise(r => setTimeout(r, still.matches ? 0 : ms));

const P = {
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3"/>',
  file: '<path d="M6 3.500h8l4.500 4.500v12.500H6z"/><path d="M14 3.500V8h4.500M9.200 14v2.500M12.250 11.500v7M15.300 13.500v3"/>',
  note: '<path d="M5 4h14v11l-5 5H5z"/><path d="M14 20v-5h5M8.500 8.500h7M8.500 12h4"/>',
  word: '<path d="M4 18 8.500 6 13 18M5.600 14h5.800"/><path d="M20 11v7M20 14.500a3 3 0 1 1-6 0 3 3 0 0 1 6 0z"/>',
  write: '<path d="M4 7h10M4 12h7M4 17h5"/><path d="m13 19 1-3.500L19.500 10l2.500 2.500L16.500 18z"/>',
  set: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  min: '<path d="M6 12h12"/>', close: '<path d="m7 7 10 10M17 7 7 17"/>', next: '<path d="m10 7 5 5-5 5"/>', back: '<path d="m14 7-5 5 5 5"/>', down: '<path d="m7 10 5 5 5-5"/>',
  globe: '<circle cx="12" cy="12" r="8.500"/><path d="M3.500 12h17M12 3.500c5 5 5 12 0 17c-5-5-5-12 0-17"/>',
  copy: '<rect x="8.500" y="8.500" width="11" height="11.500" rx="2.500"/><path d="M15.500 5.500a2 2 0 0 0-2-1.500h-7A2.500 2.500 0 0 0 4 6.500v7a2 2 0 0 0 1.500 2"/>',
  more: '<path d="M12 5.500v.1M12 12v.1M12 18.500v.1" stroke-width="3"/>', who: '<circle cx="8.500" cy="8" r="3.500"/><path d="M2.500 19a6 6 0 0 1 12 0M15.500 6.500h6M17 10.500h4.500"/>',
  check: '<path d="m5.500 12.500 4.500 4.500 8.500-10"/>', play: '<path d="M8 5.500v13l10.500-6.500z" fill="currentColor"/>', stop: '<rect x="7" y="7" width="10" height="10" rx="1.500" fill="currentColor"/>', hold: '<path d="M8.500 6.500v11M15.500 6.500v11" stroke-width="3.600"/>',
  redo: '<path d="M19 12a7 7 0 1 1-2.200-5.100M19 4v4h-4"/>', trash: '<path d="M5 7h14M10 7V4.500h4V7M7 7l1 12.500h8L17 7"/>', plus: '<path d="M12 5v14M5 12h14"/>', send: '<path d="M12 19V5M6 11l6-6 6 6"/>',
  find: '<circle cx="11" cy="11" r="6"/><path d="m15.500 15.500 4.500 4.500"/>', warn: '<path d="M12 4 2.500 20h19zM12 10v4.500M12 17.300v.1"/>', caps: '<path d="M12 4 5 11.500h4V16h6v-4.500h4zM9 20h6"/>', cloud: '<path d="M7 18.500a4.500 4.500 0 0 1-.500-9 6 6 0 0 1 11.500 1.500 3.800 3.800 0 0 1-.500 7.500z"/>', point: '<path d="M6 3v15l4-3.500 2.500 6 2.800-1.200-2.500-5.800H18z" fill="#F9FCF4"/>', people: '<circle cx="9" cy="8" r="3.500"/><path d="M3 19c0-3.500 2.500-5.500 6-5.500s6 2 6 5.500M16 5a3.500 3.500 0 0 1 0 6M17.500 14c2.300.700 3.500 2.500 3.500 5"/>',
};
export function icon(name, size = 20, w = 1.8) {
  const t = document.createElement('template');
  t.innerHTML = `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" style="flex:none;display:block">${P[name]}</svg>`;
  return t.content.firstChild;
}
export function mark(size = 20, fill = '#FFE23D', live = false) {
  const t = document.createElement('template');
  t.innerHTML = `<svg aria-hidden="true" class="mk${live ? ' live' : ''}" width="${size}" height="${size}" viewBox="2.9 1.4 21.2 21.2" fill="${fill}" style="flex:none;display:block"><g transform="translate(5.2 0) skewX(-16)"><rect x="2.4" y="8.4" width="3.4" height="6.8" rx="1.2"/><rect x="7.5" y="1.6" width="3.4" height="13.6" rx="1.2"/><rect x="12.6" y="8.8" width="3.4" height="13.6" rx="1.2"/><rect x="17.7" y="8.8" width="3.4" height="6.8" rx="1.2"/></g></svg>`;
  return t.content.firstChild;
}
export const clock = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
export const num = n => n.toLocaleString(tr('en-US', 'vi-VN'));
/** A number that already is text, with the right decimal mark. */
export const dec = s => tr(s, s.replace('.', ','));
export const count = n => tr(n === 1 ? '1 word' : `${num(n)} words`, `${num(n)} từ`);
