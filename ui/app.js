import { call, on, h, icon, mark, clock, num, dec, count, tr, speak, move, pause, SPRING } from './lib.js';
import { face, wave, painter } from './face.js';

const root = document.getElementById('app');
let B, S;                       // what the app told us at start; its settings
let page = { name: 'home' };
let talk = { phase: 'idle' }, began = 0, words = [], pressed = false;
let models = null, voices = null;      // of the API in use, for rewriting; and of OpenRouter, for speech
const sorted = { ai: 'value', speech: 'popular' };
const mobile = () => B.os === 'android';
const uid = () => Date.now();

// ---- small pieces ----

let toastEl, toastT;
function toast(text, label, act, ms = 5000) {
  toastEl?.remove(); clearTimeout(toastT);
  const gone = el => { const a = move(el, [{}, { opacity: 0, transform: 'translateY(10px)' }], 140, 'ease-in'); if (a) a.onfinish = () => el.remove(); else el.remove(); };
  toastEl = h('div', { class: 'toast', role: 'status' }, h('span', {}, text), label && h('button', { class: 'k g', onclick: () => { toastEl.remove(); act(); } }, label));
  root.append(toastEl);

  toastT = setTimeout(gone, ms, toastEl);
}
const fail = e => toast(String(e?.message ?? e));
/** Runs a command and says so when it does not work. */
const run = (name, args) => call(name, args).catch(e => { fail(e); throw e; });
const quiet = p => p.catch(() => {});

async function set(patch) {
  try { S = B.settings = await call('set', { patch }); speak(S.ui); return true; } catch (e) { fail(e); return false; }
}
const go = (name, arg = {}) => { page = { ...arg, name }; return draw(); };
const again = () => draw(true);

const nice = k => ({ CapsLock: 'Caps Lock', Win: B.os === 'macos' ? 'Cmd' : B.os === 'linux' ? 'Super' : 'Win', Alt: B.os === 'macos' ? 'Option' : 'Alt' })[k] ?? k;
/** The shortcut that works here: Mac and Linux cannot hold a lone Caps Lock. */
function keys(which) {
  const b = S.binds[which], fix = { hold: B.os === 'linux' ? ['F9'] : ['Alt', 'Space'], hands_free: ['Ctrl', 'Alt', 'Space'], command: ['Alt', 'Shift', 'Space'], paste_last: ['Alt', 'Shift', 'Z'] };
  const mods = ['Ctrl', 'Alt', 'Shift', 'Win'];
  return B.os !== 'windows' && (b.length < 2 || b.every(k => mods.includes(k))) ? fix[which] : b;
}
const combo = which => keys(which).map(nice).join(' + ');

function when(id) {
  const d = new Date(id), days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(id).setHours(0, 0, 0, 0)) / 864e5);
  return { days, time: `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`, day: days === 0 ? tr('Today', 'Hôm nay') : days === 1 ? tr('Yesterday', 'Hôm qua') : date(d) };
}
const date = d => tr(d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' }), `${d.getDate()}/${d.getMonth() + 1}`);
const long = s => s >= 3600 ? `${Math.floor(s / 3600)} ${tr('hr', 'giờ')} ${Math.round(s % 3600 / 60)} ${tr('min', 'phút')}` : s >= 60 ? `${Math.round(s / 60)} ${tr('min', 'phút')}` : `${Math.round(s)} ${tr('sec', 'giây')}`;

function bar(back, title, right) {
  return h('header', { class: 'bar', 'data-tauri-drag-region': true, style: back ? 'padding-left:16px' : null },
    back ? h('button', { class: 'back', onclick: back, 'aria-label': tr('Back, ', 'Quay lại, ') + title }, icon('back', 22), h('span', {}, title))
      : h('div', { class: 'brand', 'data-tauri-drag-region': true }, mark(), 'BlitzFlow'),
    right,
    !back && h('button', { class: 'ib', id: 'gear', 'aria-label': gear(), onclick: () => go('settings') }, icon('set')),
    !mobile() && h('button', { class: 'ib', 'aria-label': tr('Minimize', 'Thu nhỏ'), onclick: () => call('window', { what: 'min' }) }, icon('min')),
    !mobile() && h('button', { class: 'ib', 'aria-label': tr('Close the window', 'Đóng cửa sổ'), onclick: () => call('window', { what: 'close' }) }, icon('close')));
}
const TABS = () => [['home', 'mic', tr('Talk', 'Nói')], ['notes', 'note', tr('Notes', 'Ghi chú')], ['words', 'word', tr('Words', 'Từ')], ['write', 'write', tr('Rewrite', 'Viết lại')]];
let navEl, navIn;
/** The same element on every page, so its keys go down and come up instead of being swapped. */
const nav = () => {
  if (navIn !== tr('en', 'vi')) { navIn = tr('en', 'vi'); navEl = h('nav', { class: 'nav', 'aria-label': tr('Main sections', 'Mục chính') }, TABS().map(([n, i, t]) => h('button', { 'data-n': n, class: 'k', onclick: () => go(n) }, icon(i, 22), h('span', {}, t)))); }
  return navEl;
};
const press = () => navEl?.childNodes.forEach(b => { const on = b.dataset.n === page.name; b.classList.toggle('dn', on); b.classList.toggle('g', !on); if (on) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current'); });
const stood = {};
/** One key that slides under the chosen name. */
const segs = (list, cur, pick) => {
  const id = list.map(([v]) => v).join(), i = Math.max(0, list.findIndex(([v]) => v === cur)), was = stood[id];
  stood[id] = i;
  return h('div', { class: 'tabs rec', role: 'group', style: `--n:${list.length};--i:${i}` }, h('i', { class: 'k s thumb', 'data-by': was == null || was === i ? null : was - i }), list.map(([v, t]) =>
    h('button', { class: 'flat', 'aria-pressed': String(v === cur), onclick: () => pick(v) }, t)));
};
/** Slides the keys that were just put somewhere else. Gives back which way. */
const glide = (el, yes = true) => { let to = 0; el.querySelectorAll('.thumb[data-by]').forEach(t => { const by = t.dataset.by; delete t.dataset.by; to = -Math.sign(by); if (yes) move(t, [{ transform: `translateX(calc(${by} * (100% + 4px)))` }, { transform: 'none' }], 300, SPRING); }); return to; };
const toggle = (label, on, flip, sub) => h('label', { class: 'row', style: 'cursor:pointer' },
  h('span', { class: 't' }, label, sub && h('span', { class: 'sub' }, sub)),
  h('input', { type: 'checkbox', class: 'sw', checked: on, onchange: e => flip(e.target.checked, e.target) }));
const choose = (label, list, cur, f, plain) => {
  const now = h('span', { class: 'one' }, list.find(([v]) => v === cur)?.[1] ?? cur);
  const s = opens(h('button', { class: 'k s sc' }, now, icon('down', 16, 2.2)), label, list, cur, (v, t) => { now.textContent = t; f(v); });
  return plain ? s : h('div', { class: 'row' }, h('span', { class: 't' }, label), s);
};
/** Makes a button open the app's own menu: `list` is [value, text] pairs, `f` hears about a new choice. Without `cur` they are things to do. */
function opens(b, label, list, cur, f) {
  const say = () => b.setAttribute('aria-label', cur == null ? label : `${label}: ${list.find(([v]) => v === cur)?.[1] ?? cur}`);
  say(); b.setAttribute('aria-haspopup', 'listbox'); b.setAttribute('aria-expanded', 'false');
  b.addEventListener('click', () => {
    const shut = () => {
      if (veil.inert) return;
      b.setAttribute('aria-expanded', 'false'); if (b.isConnected) b.focus({ preventScroll: true });
      veil.inert = true;
      const a = move(veil, [{}, { opacity: 0 }], 120, 'ease-in', { fill: 'forwards' });
      move(box, [{}, { transform: 'scale(.95)' }], 120, 'ease-in', { fill: 'forwards' });
      if (a) a.onfinish = () => veil.remove(); else veil.remove();
    };
    const items = list.map(([v, t]) => h('button', { class: 'mi', role: 'option', 'aria-selected': String(v === cur), onclick: () => { shut(); if (v === cur) return; if (cur != null) { cur = v; say(); } f(v, t); } }, h('span', { class: 'one' }, t), v === cur && icon('check', 20, 2.8)));
    const box = h('div', { class: 'menu', role: 'listbox', 'aria-label': label }, items);
    const veil = h('div', { class: 'veil', onclick: e => { if (e.target === veil) shut(); }, onkeydown: e => {
      const n = items.indexOf(document.activeElement), to = { ArrowDown: n + 1, ArrowUp: n - 1, Home: 0, End: items.length - 1 }[e.key];
      if (e.key === 'Escape' || e.key === 'Tab') { e.preventDefault(); shut(); } else if (to != null) { e.preventDefault(); items[(to + items.length) % items.length].focus(); }
    } }, box);
    root.append(veil); b.setAttribute('aria-expanded', 'true');
    // below the button if it fits there, else above; never past the edges
    const r = b.getBoundingClientRect(), w = innerWidth, H = innerHeight, under = H - r.bottom - 24, over = r.top - 24, down = under >= Math.min(box.scrollHeight, 260) || under >= over;
    box.style.minWidth = `${Math.max(r.width, 176)}px`;
    box.style.maxHeight = `${down ? under : over}px`;
    if (r.left + r.width / 2 < w / 2) box.style.left = `${Math.max(12, r.left)}px`; else box.style.right = `${Math.max(12, w - r.right)}px`;
    if (down) box.style.top = `${r.bottom + 10}px`; else box.style.bottom = `${H - r.top + 8}px`;
    box.style.transformOrigin = `${box.style.left ? 'left' : 'right'} ${down ? 'top' : 'bottom'}`;
    move(veil, [{ opacity: 0 }, { opacity: 1 }], 140, 'ease-out'); move(box, [{ transform: 'scale(.86)' }, { transform: 'none' }], 240, SPRING);
    const on = items[Math.max(0, list.findIndex(([v]) => v === cur))];
    on.focus({ preventScroll: true }); box.scrollTop = on.offsetTop - box.clientHeight / 2 + 24;
  });
  return b;
}
/** A meeting nobody named goes by the time of day. */
const called = m => { const t = new Date(m.id).getHours(); return m.title || (t < 11 ? tr('Morning meeting', 'Cuộc họp sáng') : t < 14 ? tr('Midday meeting', 'Cuộc họp trưa') : t < 18 ? tr('Afternoon meeting', 'Cuộc họp chiều') : tr('Evening meeting', 'Cuộc họp tối')); };
const side = me => me ? tr('You', 'Bạn') : tr('Them', 'Bên kia');

// ---- languages ----

/** In English and in Vietnamese. */
const NAMES = { vi: ['Vietnamese', 'Việt'], en: ['English', 'Anh'], es: ['Spanish', 'Tây Ban Nha'], it: ['Italian', 'Ý'], pt: ['Portuguese', 'Bồ Đào Nha'], zh: ['Mandarin Chinese', 'Trung'], yue: ['Cantonese', 'Quảng Đông'], ja: ['Japanese', 'Nhật'], ko: ['Korean', 'Hàn'], th: ['Thai', 'Thái'], lo: ['Lao', 'Lào'], km: ['Khmer', 'Khmer'], my: ['Burmese', 'Miến Điện'], id: ['Indonesian', 'Indonesia'], ms: ['Malay', 'Mã Lai'], fr: ['French', 'Pháp'], de: ['German', 'Đức'], ru: ['Russian', 'Nga'], uk: ['Ukrainian', 'Ukraina'], be: ['Belarusian', 'Belarus'], nl: ['Dutch', 'Hà Lan'], sv: ['Swedish', 'Thụy Điển'], no: ['Norwegian', 'Na Uy'], da: ['Danish', 'Đan Mạch'], is: ['Icelandic', 'Iceland'], af: ['Afrikaans', 'Afrikaans'], pl: ['Polish', 'Ba Lan'], cs: ['Czech', 'Séc'], sk: ['Slovak', 'Slovakia'], hu: ['Hungarian', 'Hungary'], fi: ['Finnish', 'Phần Lan'], et: ['Estonian', 'Estonia'], lt: ['Lithuanian', 'Litva'], lv: ['Latvian', 'Latvia'], ro: ['Romanian', 'Romania'], sq: ['Albanian', 'Albania'], bg: ['Bulgarian', 'Bulgaria'], sr: ['Serbian', 'Serbia'], hr: ['Croatian', 'Croatia'], bs: ['Bosnian', 'Bosnia'], sl: ['Slovenian', 'Slovenia'], mk: ['Macedonian', 'Macedonia'], el: ['Greek', 'Hy Lạp'], tr: ['Turkish', 'Thổ Nhĩ Kỳ'], az: ['Azerbaijani', 'Azerbaijan'], ar: ['Arabic', 'Ả Rập'], he: ['Hebrew', 'Do Thái'], fa: ['Persian', 'Ba Tư'], 'ku-Kurmanji': ['Kurdish (Kurmanji)', 'Kurd (Kurmanji)'], 'ku-Sorani': ['Kurdish (Sorani)', 'Kurd (Sorani)'], hi: ['Hindi', 'Hindi'], mr: ['Marathi', 'Marathi'], ur: ['Urdu', 'Urdu'], bn: ['Bengali', 'Bengal'], gu: ['Gujarati', 'Gujarat'], pa: ['Punjabi', 'Punjab'], si: ['Sinhala', 'Sinhala'], or: ['Odia', 'Odia'], as: ['Assamese', 'Assam'], ta: ['Tamil', 'Tamil'], te: ['Telugu', 'Telugu'], kn: ['Kannada', 'Kannada'], ml: ['Malayalam', 'Malayalam'], ka: ['Georgian', 'Gruzia'], hy: ['Armenian', 'Armenia'], kk: ['Kazakh', 'Kazakh'], ky: ['Kyrgyz', 'Kyrgyz'], uz: ['Uzbek', 'Uzbek'], tg: ['Tajik', 'Tajik'], tk: ['Turkmen', 'Turkmen'], tt: ['Tatar', 'Tatar'], ba: ['Bashkir', 'Bashkir'], mn: ['Mongolian', 'Mông Cổ'], am: ['Amharic', 'Amhara'] };
const named = c => NAMES[c] ? tr(...NAMES[c]) : c;
const tongue = c => tr('', 'Tiếng ') + named(c);
/** "auto" and what it covers. */
const listen = () => S.langs.length > 1 ? { auto: S.langs.length === 2 ? S.langs.map(named).join(', ') : tr(`${S.langs.length} languages`, `${S.langs.length} thứ tiếng`), ...Object.fromEntries(S.langs.map(c => [c, tongue(c)])) } : { auto: tongue(S.langs[0]) };
let tongues = { all: [], loading: '', pct: 0, error: '' };
on('settings', v => { S = B.settings = v; speak(S.ui); if (page.name === 'home') news(); });
on('langs', v => { const ended = tongues.loading && !v.loading; tongues = v; page.langs?.(ended); if (ended && v.error) toast(v.error); });
const add = async code => { try { tongues = await call('langs', { what: 'add', code }); page.langs?.(); } catch (e) { fail(e); } };

// ---- new versions ----

let up = { phase: 'idle' };
const fresh = () => !!up.version;
const gear = () => fresh() ? tr('Settings, update available', 'Cài đặt, có bản mới') : tr('Settings', 'Cài đặt');
function upRow() {
  const at = up.checked ? when(up.checked) : null, pct = ['loading', 'ready', 'installing'].includes(up.phase);
  const sub = { checking: tr('Looking for a new version…', 'Đang xem có bản mới không…'), loading: tr(`Downloading version ${up.version}, ${up.pct}%`, `Đang tải bản ${up.version}, ${up.pct}%`), ready: tr(`Version ${up.version} is ready.`, `Bản ${up.version} đã tải xong.`) + (B.os === 'windows' && S.auto_update ? tr(' It installs while you are away.', ' Tự cài khi bạn nghỉ tay.') : ''), installing: B.os === 'windows' ? tr('Installing. BlitzFlow will open again by itself.', 'Đang cài. BlitzFlow sẽ tự mở lại.') : tr('Waiting for Android to install it.', 'Đang chờ Android cài.'), error: up.text, found: tr(`Version ${up.version} is available.`, `Có bản ${up.version}.`) }[up.phase]
    ?? (at ? tr(`Up to date. Checked ${at.days < 2 ? at.day.toLowerCase() : at.day} at ${at.time}.`, `Bản mới nhất. Xem lúc ${at.time}, ${at.day.toLowerCase()}.`) : tr('Not checked for updates yet.', 'Chưa kiểm tra bản mới.'));
  const busy = ['checking', 'loading', 'installing'].includes(up.phase);
  return h('div', { class: 'row', id: 'up', style: 'min-height:66px' }, h('span', { class: 't' }, `BlitzFlow ${B.version}`, h('span', { class: 'sub', role: 'status', style: `display:block;padding-bottom:8px${up.phase === 'error' ? ';color:#FFB09C' : ''}` }, sub)),
    pct && up.phase === 'loading' ? h('progress', { max: 100, value: up.pct, 'aria-label': tr('Downloading', 'Đang tải') }) : !busy && h('button', { class: fresh() ? 'k s' : 'k s g', style: 'height:38px;margin-bottom:4px;padding:0 14px;flex:none', onclick: () => run('update', { what: fresh() ? 'go' : 'check' }).catch(() => {}) },
      fresh() ? up.installs ? up.phase === 'error' ? tr('Try again', 'Thử lại') : tr('Update', 'Cập nhật') : tr('Download page', 'Mở trang tải') : tr('Check', 'Kiểm tra')));
}
on('update', v => {
  up = v;
  document.getElementById('up')?.replaceWith(upRow());
  document.getElementById('gear')?.setAttribute('aria-label', gear());
});

/** Asks once more on the button itself before deleting. */
function sure(btn, act) {
  let armed = false;
  btn.addEventListener('click', () => {
    if (armed) return act();
    armed = true;
    const old = [...btn.childNodes];
    btn.classList.replace('g', 'c'); btn.replaceChildren(tr('Delete?', 'Xóa hẳn?'));
    setTimeout(() => { armed = false; btn.classList.replace('c', 'g'); btn.replaceChildren(...old); }, 2500);
  });
  return btn;
}
function copyButton(text, id, cls = 'ib dim cp') {
  const b = h('button', { class: cls, 'aria-label': tr('Copy', 'Sao chép'), title: tr('Copy', 'Sao chép'), onclick: async () => {
    await run('copy', { text, id });
    b.classList.add('ok'); b.replaceChildren(icon('check'));
    setTimeout(() => { b.classList.remove('ok'); b.replaceChildren(icon('copy')); }, 1300);
  } }, icon('copy'));
  return b;
}
function entry(i) {
  const w = when(i.id);
  const retry = h('button', { class: 'k s', style: 'height:36px;margin:12px 0 4px;padding:0 13px;font-size:14px;flex:none', onclick: async () => {
    retry.replaceChildren(tr('Trying', 'Đang thử')); retry.disabled = true;
    await quiet(run('retry', { id: i.id }));
    again();
  } }, tr('Try again', 'Thử lại'));
  return h('li', { class: 'it', 'data-id': i.id },
    h('button', { class: 'o', onclick: () => go('item', { id: i.id, back: page }) },
      h('span', { class: 'cl' }, i.waiting ? tr('Not turned into text yet', 'Chưa viết ra chữ được') : i.text),
      h('span', { class: 'meta' }, w.time, i.app && ` · ${i.app}`, i.waiting && ` · ${long(i.secs)}`, i.ai && ' · AI', i.loose && [' · ', h('b', {}, tr('not pasted', 'chưa dán'))])),
    i.waiting ? retry : copyButton(i.text, i.id));
}

// ---- playing a recording ----

let heard;
on('play', v => heard?.(v));
/** BlitzFlow plays it and not this page: Windows can silence the web pages of all apps at once. `at` hears the second it is at, and nothing once it stops. */
function player(id, at) {
  let n = 0;
  return {
    stop() { if (!n) return; n = 0; heard = null; quiet(call('play', { id: null })); at(); },
    /** `from` is the second of a meeting to start at; a dictated text has none. */
    async start(from) {
      n = 0;
      const k = await run('play', { id, from });
      n = k;
      heard = v => { if (v.n !== n) return; if (v.at == null) { n = 0; heard = null; } at(v.at); };
    },
  };
}
/** The meeting that plays or was paused, and the second it is at. Its page may be drawn again meanwhile. */
let tape = {};

// ---- talking ----

function pressKey(e) {
  if (e.button > 0) return;
  e.preventDefault();
  try { e.currentTarget.setPointerCapture(e.pointerId); } catch { /* already gone */ }
  if (talk.phase === 'listening') { quiet(call('talk', { what: 'stop' })); return; }
  pressed = true;
  quiet(run('talk', { what: 'start' }));
}
function letGo() {
  if (!pressed) return;
  pressed = false;
  if (!talk.free) quiet(call('talk', { what: 'stop' }));
}
function keyed(e, f) { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); if (!e.repeat) f({ button: 0, preventDefault() {}, currentTarget: e.currentTarget }); } }
const holdProps = () => ({ onpointerdown: pressKey, onpointerup: letGo, onpointercancel: letGo, onkeydown: e => keyed(e, pressKey), onkeyup: e => keyed(e, letGo), oncontextmenu: e => e.preventDefault() });

const talkKey = () => h('div', { class: 'pair' }, h('div', { class: 'hole talk', id: 'talk' }, h('button', { class: 'big', 'aria-label': tr('Hold to talk, let go to paste', 'Giữ để nói, thả để dán'), ...holdProps() },
  h('span', { class: 'cap' }, h('span', { class: 'kl' }, icon(mobile() ? 'mic' : 'caps', 18), h('span', {}, mobile() ? tr('Microphone', 'Micro') : combo('hold')), h('span', { class: 'led' })), h('span', { class: 'd', id: 'legend' }, tr('Hold to talk', 'Giữ để nói'))))),
  h('div', { class: 'hole bring' }, h('button', { class: 'big', id: 'bring', 'aria-label': tr('Turn an audio file into text', 'Lấy chữ từ file ghi âm'), title: tr('Turn an audio file into text', 'Lấy chữ từ file ghi âm'), onclick: () => quiet(run('bring')) }, h('span', { class: 'cap' }, icon('file', 28)))));
// chosen, dropped or shared files are on their way to becoming text; somebody new sees the introduction first
let came = [];
const land = () => { if (!came.length || !S?.welcomed) return; const ids = came; came = []; return ids.length === 1 ? go('meet', { id: ids[0] }) : go('notes', { tab: 'meets' }); };
const brought = ids => { came.push(...ids); return land(); };
const ears = [on('brought', ids => quiet(Promise.resolve(brought(ids)))), on('oops', fail)];
let over;
const lift = () => { over?.remove(); over = null; };
on('tauri://drag-enter', v => { if (over || !v?.paths?.length) return; root.append(over = h('div', { class: 'drop' }, icon('file', 56), h('p', { class: 'h' }, tr('Drop to turn it into text', 'Thả vào để lấy chữ')))); });
on('tauri://drag-leave', lift); on('tauri://drag-drop', lift);
/** What a recording that is not text yet is up to. */
const stage = (id, pct, file) => pct == null && file ? tr('Waiting its turn', 'Đang chờ tới lượt') : tr('Transcribing', 'Đang viết ra chữ') + (pct ? ` · ${pct}%` : '');
on('wrote', ([id, pct]) => document.querySelectorAll(`[data-stage="${id}"]`).forEach(e => { e.textContent = stage(id, pct); }));

/** The yellow light over the whole window while the microphone is open. Changes in place so the held key is never replaced. */
function light() {
  const on = talk.phase === 'listening', busy = talk.phase === 'writing';
  root.classList.toggle('on', on);
  const hole = document.getElementById('talk'), l = document.getElementById('legend');
  hole?.classList.toggle('on', on);
  hole?.classList.toggle('lit', on);
  if (l) l.textContent = on ? talk.free ? tr('Press to finish', 'Bấm để xong') : tr('Let go to finish', 'Thả để xong') : busy ? tr('Writing…', 'Đang viết…') : tr('Hold to talk', 'Giữ để nói');
  const w = document.getElementById('words');
  if (w) w.replaceChildren(words.length ? h('p', { class: 'd' }, words.map(x => h('span', { style: `font-stretch:${Math.round(66 + x.v * 56)}%;font-weight:${Math.round(380 + x.v * 480)}` }, x.t)))
    : h('p', { class: 'wait' }, S.cloud ? tr('Just talk. Your words appear when you finish.', 'Cứ nói tự nhiên, nói xong chữ sẽ hiện.') : tr('Just talk. Your words will appear here.', 'Cứ nói tự nhiên, chữ sẽ hiện ở đây.')));
}
const flood = () => h('div', { class: 'flood win lit', 'aria-live': 'polite' },
  h('div', { class: 'bar', style: 'padding-right:20px;gap:9px;font-weight:650' }, mark(20, '#0B2E27', true), h('span', { style: 'flex:1' }, tr('Listening', 'Đang nghe')), h('span', { id: 'time', style: 'font-variant-numeric:tabular-nums' }, '0:00')),
  h('div', { class: 'words', id: 'words' }),
  h('div', { class: 'acts' },
    h('button', { class: 'k c', onclick: () => call('talk', { what: 'cancel' }) }, !mobile() && h('small', {}, 'Esc'), tr('Cancel', 'Hủy')),
    h('button', { class: 'k', onclick: () => call('talk', { what: 'free' }) }, !mobile() && h('small', { style: 'color:#46605A' }, 'Space'), tr('Hands-free', 'Rảnh tay'))));
setInterval(() => { const t = document.getElementById('time'); if (t && talk.phase === 'listening') t.textContent = clock((Date.now() - began) / 1000); }, 250);

// ---- pages ----

const pages = {
  async home() {
    const { items, today } = await call('history', { q: '', skip: 0, n: 30 });
    const recent = items[0] && when(items[0].id).days === 0;
    return [bar(), h('section', { class: 'pg' },
      h('div', { style: 'flex:none;height:44px;display:flex;align-items:center;justify-content:space-between' },
        h('button', { class: 'link h', style: 'font-size:22px;font-weight:750;color:var(--fg)', 'aria-label': tr('Open the full history', 'Mở toàn bộ lịch sử'), onclick: () => go('history') }, recent || !items.length ? tr('Today', 'Hôm nay') : tr('Recent', 'Gần đây'), icon('next', 20, 2.2)),
        h('button', { class: 'link', 'aria-label': tr('Statistics', 'Thống kê'), onclick: () => go('stats') }, count(today), icon('next', 16))),
      items.length ? h('ul', { class: 'grow fade', style: 'padding-bottom:14px' }, items.map(entry))
        : h('div', { class: 'grow' }, h('div', { class: 'empty' }, h('p', { class: 'h' }, tr('Nothing here yet', 'Chưa có câu nào')), h('p', { class: 'sub', style: 'font-size:16px;line-height:22px' }, mobile() ? tr('Tap a text box in any app and the BlitzFlow button appears. Tap the button to talk.', 'Chạm vào ô gõ chữ ở app bất kỳ, nút BlitzFlow sẽ hiện ra. Chạm nút để nói.') : tr(`Put the cursor where you want to type, hold ${combo('hold')} and talk.`, `Đặt con trỏ vào ô cần gõ, giữ ${combo('hold')} rồi nói.`))))),
      h('div', { style: 'flex:none;height:44px;display:flex;align-items:center;justify-content:space-between;padding:0 20px' },
        pick('globe', { ...listen(), more: tr('Add a language…', 'Thêm ngôn ngữ…') }, S.lang, v => v === 'more' ? go('langs', { from: 'home' }) : set({ lang: v }).then(again), tr('Language', 'Ngôn ngữ')),
        S.ai ? h('button', { class: 'link', onclick: () => go('ai', { back: page }) }, icon('write', 17), tr('AI is on', 'AI đang bật')) : S.cloud ? h('button', { class: 'link', onclick: () => go('speech', { from: 'home' }) }, icon('cloud', 17), 'OpenRouter') : h('span', { class: 'sub' }, tr('On your device', 'Chạy trên máy'))),
      flood(), talkKey(), nav()];
  },

  async history() {
    const list = h('ul', { class: 'grow', style: 'padding-bottom:16px' });
    let n = 0, more = true, busy = false, last = '', turn = 0;
    const load = async fresh => {
      if (busy && !fresh || !more && !fresh) return;
      const t = fresh ? ++turn : turn;
      busy = true;
      if (fresh) { n = 0; last = ''; }
      const { items } = await call('history', { q: page.q ?? '', skip: n, n: 40 });
      busy = false;
      if (t !== turn) return;
      if (fresh) list.replaceChildren();
      n += items.length; more = items.length === 40;
      for (const i of items) {
        const d = when(i.id).day;
        if (d !== last) list.append(h('li', {}, h('h2', { class: 'h2', style: 'margin:14px 0 4px;font-size:17px' }, last = d)));
        list.append(entry(i));
      }
      if (!n) list.append(h('li', { class: 'sub', style: 'padding-top:16px;font-size:16px' }, page.q ? tr('Nothing matches.', 'Không có câu nào khớp.') : tr('Nothing here yet.', 'Chưa có câu nào.')));
    };
    list.addEventListener('scroll', () => { if (list.scrollTop + list.clientHeight > list.scrollHeight - 300) quiet(load()); });
    await load(true);
    let t;
    return [bar(() => go('home'), tr('History', 'Lịch sử')), h('div', { class: 'pg' },
      h('input', { class: 'in', type: 'search', id: 'find', style: 'height:46px;flex:none;margin-top:4px', placeholder: tr('Search text or app name', 'Tìm chữ hoặc tên app'), 'aria-label': tr('Search the history', 'Tìm trong lịch sử'), value: page.q ?? '', oninput: e => { page.q = e.target.value; clearTimeout(t); t = setTimeout(() => quiet(load(true)), 160); } }), list)];
  },

  async item() {
    const i = await call('item', { id: page.id }), w = when(i.id), back = () => go(page.back?.name ?? 'home', page.back);
    const tab = i.waiting ? 'raw' : page.tab ?? 'clean';
    const size = i.text.length < 60 ? [32, 39] : i.text.length < 160 ? [23, 30] : [18, 25];
    const area = h('textarea', { class: 'paper sel', 'aria-label': tr('Edit the text', 'Sửa chữ'), spellcheck: 'false', style: `font-size:${size[0]}px;line-height:${size[1]}px`, value: i.text, oninput: () => { save.hidden = area.value === i.text; } });
    const save = h('button', { class: 'k g s2', style: 'height:38px;flex:none;align-self:flex-end;margin-bottom:6px', hidden: true, onclick: async () => {
      const p = await run('edit', { id: i.id, text: area.value.trim() });
      i.text = area.value.trim(); save.hidden = true;
      if (p) toast(tr(`Write “${p.to}” whenever it hears “${p.from}”?`, `Lần sau viết “${p.from}” thành “${p.to}”?`), tr('Remember', 'Nhớ'), async () => { B.dict.unshift(p); await run('put', { what: 'dict', list: B.dict }); }, 9000);
    } }, tr('Save changes', 'Lưu sửa'));
    const raw = h('div', { class: 'grow sel' }, i.words.length ? h('p', { class: 'd', style: 'display:flex;flex-wrap:wrap;gap:0 .22em;font-size:34px;line-height:1.06;letter-spacing:-.02em' }, i.words.map(x => h('span', { style: `font-stretch:${Math.round(66 + x.v * 56)}%;font-weight:${Math.round(380 + x.v * 480)}` }, x.t)))
      : h('p', { style: 'font-size:17px;line-height:23px' }, i.waiting ? tr('This recording is not text yet. Play it, or recognize it again.', 'Bản ghi này chưa thành chữ. Bạn nghe lại hoặc thử nhận dạng lại.') : tr('The AI wrote this text. Nothing was spoken.', 'Chữ này do AI viết, không có lời nói.')));
    const bars = i.bars.map(b => h('i', { style: `width:4px;border-radius:2px;background:#4FAE92;transition:background 120ms;height:${Math.round(4 + b * 38)}px` }));
    let on = false;
    /** How far the recording is, 0 to 1; nothing when it is not playing. */
    const at = p => {
      if (on !== (p != null)) { on = p != null; play.replaceChildren(icon(on ? 'stop' : 'play', 22)); play.setAttribute('aria-label', on ? tr('Stop', 'Dừng') : tr('Play the recording', 'Nghe lại')); }
      bars.forEach((b, n) => { b.style.background = on && n / bars.length <= p ? '#F9FCF4' : '#4FAE92'; });
    };
    const sound = player(i.id, s => at(s == null ? null : s / i.secs));
    const play = h('button', { class: 'k s', 'aria-label': tr('Play the recording', 'Nghe lại'), style: 'flex:none;width:46px;height:44px;padding:0', onclick: () => { if (on) return sound.stop(); at(0); sound.start().catch(() => at()); } }, icon('play', 22));
    leave = sound.stop;
    const redo = h('button', { class: 'k g', style: 'height:46px;font-size:15px', disabled: !i.audio, onclick: async () => { redo.replaceChildren(tr('Recognizing', 'Đang nghe lại')); await quiet(run('retry', { id: i.id })); again(); } }, icon('redo'), tr('Recognize again', 'Nhận dạng lại'));
    return [bar(back, `${w.day}, ${w.time}${i.app ? ' · ' + i.app : ''}`),
      h('div', { class: 'pg', style: 'gap:12px;padding-bottom:20px' },
        !i.waiting && segs([['clean', tr('Cleaned up', 'Đã gọn')], ['raw', tr('Original', 'Lời gốc')]], tab, t => go('item', { ...page, tab: t })),
        h('div', { class: 'plate', style: 'flex:1;min-height:0;padding:16px 18px 10px 20px;display:flex;flex-direction:column;margin-bottom:10px' }, tab === 'clean' ? [h('div', { style: 'flex:1;min-height:0' }, area), save] : raw),
        i.audio && h('div', { class: 'rec', style: 'flex:none;height:62px;border-radius:20px;padding:0 16px 4px 10px;box-sizing:border-box;display:flex;align-items:center;gap:16px' }, play,
          h('div', { class: 'wv', style: 'flex:1;height:44px', 'aria-hidden': 'true' }, bars),
          h('span', { class: 'sub', style: 'font-weight:600' }, clock(i.secs))),
        !i.waiting && h('button', { class: 'k', style: 'height:50px;flex:none;margin-bottom:4px;font-size:17px', onclick: async e => { const b = e.currentTarget; await run('copy', { text: area.value, id: i.id }); b.replaceChildren(icon('check'), tr('Copied', 'Đã chép')); } }, icon('copy'), tr('Copy', 'Sao chép')),
        h('div', { style: 'flex:none;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px' },
          redo, sure(h('button', { class: 'k g', style: 'height:46px;font-size:15px' }, icon('trash'), tr('Delete', 'Xóa')), async () => { await run('remove', { id: i.id }); back(); })))];
  },

  async notes() {
    const tab = page.tab ?? 'notes', head = h('div', { style: 'flex:none;padding:0 20px' }, segs([['notes', tr('Notes', 'Ghi chú')], ['meets', tr('Meetings', 'Cuộc họp')]], tab, t => go('notes', { tab: t })));
    if (tab === 'meets') {
      const m = await call('meetings');
      const flip = async () => { await run('meet', { what: m.rec ? 'stop' : 'start', id: 0, text: '' }); hole.classList.toggle('on', !m.rec); hole.classList.toggle('lit', !m.rec); await pause(140); again(); };
      const online = m.rec ? !m.rec.room : S.meet_online && !mobile();
      const t0 = Date.now() - (m.rec?.secs ?? 0) * 1000, time = h('span', { style: 'font-variant-numeric:tabular-nums' }, m.rec ? clock(m.rec.secs) : '');
      if (m.rec) { const t = setInterval(() => { time.textContent = clock((Date.now() - t0) / 1000); }, 500); leave = () => clearInterval(t); }
      const hole = h('div', { class: 'hole' + (m.rec ? ' on lit' : ''), style: 'height:132px;flex:none;margin-top:14px;padding-bottom:13px' }, h('button', { class: 'big', 'aria-pressed': String(!!m.rec), onclick: flip },
        h('span', { class: 'cap', style: 'bottom:24px;display:flex;flex-direction:column;justify-content:center;gap:8px;padding:0 20px 0 21px' }, h('span', { class: 'kl' }, icon('people', 20), h('span', {}, m.rec ? time : online ? tr('Both sides', 'Ghi cả hai bên') : tr('One microphone', 'Một micro')), h('span', { class: 'led' })), h('span', { class: 'd', style: 'font-size:min(28px,7vw);line-height:34px;font-weight:800;font-stretch:110%;letter-spacing:-.03em;white-space:nowrap' }, m.rec ? tr('Press to stop', 'Bấm để dừng') : tr('Record a meeting', 'Ghi cuộc họp')))));
      return [bar(), head, h('div', { class: 'pg' },
        hole,
        !m.rec && !mobile() && h('div', { style: 'flex:none;margin-top:8px' }, segs([['on', tr('Online', 'Họp online')], ['in', tr('In person', 'Gặp trực tiếp')]], online ? 'on' : 'in', v => set({ meet_online: v === 'on' }).then(again))),
        h('p', { class: 'sub', style: 'flex:none;margin-top:10px' }, m.rec?.alone ? tr(`Only your side is recorded. ${m.rec.alone}`, `Chỉ ghi được tiếng bạn. ${m.rec.alone}`)
          : online ? tr('Records your microphone and everything this computer plays: Zoom, Meet, Teams or any other app. Wear headphones so the two sides stay apart.', 'Ghi micro của bạn và mọi tiếng máy đang phát: Zoom, Meet, Teams hay app khác. Đeo tai nghe để hai bên không lẫn vào nhau.')
          : mobile() ? tr('Keep the phone close to whoever is speaking. Android only allows the microphone.', 'Đặt điện thoại gần người nói. Android chỉ cho ghi qua micro.') : tr('Records only the microphone. Keep it close to whoever is speaking.', 'Chỉ ghi qua micro. Đặt máy gần người nói.')),
        h('ul', { class: 'grow fade', style: 'margin-top:14px;padding-bottom:16px' }, m.list.map(x => {
          const top = Math.max(.1, ...x.me, ...x.them), w = when(x.id);
          return h('li', { style: 'border-top:1px solid var(--ln)' }, h('button', { class: 'o', style: 'width:100%;display:flex;align-items:center;gap:14px;padding:12px 0;border:0;background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onclick: () => go('meet', { id: x.id }) },
            h('span', { style: 'flex:1;min-width:0' }, h('span', { class: 'one', style: 'display:block;font-size:17px;line-height:22px;font-weight:650' }, called(x)), h('span', { class: 'sub', style: 'display:block' }, x.busy ? h('span', { 'data-stage': x.id }, stage(x.id, m.writing[x.id], x.file)) : `${w.day} · ${long(x.secs)}`)),
            h('span', { class: 'wv', 'aria-hidden': 'true', style: 'width:88px;height:36px;margin-right:6px' }, x.me.map((a, n) => [a, x.them[n]]).filter((_, n) => n % 3 === 0).map(([a, b]) => h('i', { style: `width:4px;border-radius:2px;height:${Math.round(4 + Math.max(a, b) / top * 30)}px;background:${a > b || x.room ? '#F3F6EC' : '#4FAE92'}` })))));
        }), !m.list.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, S.cloud ? tr('Press when the meeting starts. Afterwards, the recording is sent to OpenRouter to write down what was said.', 'Bấm khi bắt đầu họp. Xong, bản ghi được gửi tới OpenRouter để viết lại lời nói.') : tr('Press when the meeting starts. Afterwards, BlitzFlow writes down what was said, right on your device.', 'Bấm khi bắt đầu họp. Xong, BlitzFlow viết lại lời nói ngay trên máy.')))), nav()];
    }
    const area = h('textarea', { class: 'paper sel', id: 'draft', 'aria-label': tr('New note', 'Ghi chú mới'), placeholder: mobile() ? tr('Type a note', 'Gõ ghi chú') : tr(`Type, or hold ${combo('hold')} to talk`, `Gõ, hoặc giữ ${combo('hold')} để nói`), style: 'height:92px;font-size:23px;line-height:30px', value: page.text ?? localStorage.draft ?? '', oninput: () => { if (!page.edit) localStorage.draft = area.value; } });
    const keep = list => { B.notes = list; return run('put', { what: 'notes', list }); };
    const save = async () => {
      const text = area.value.trim();
      if (!text) return area.focus();
      await keep(page.edit ? B.notes.map(n => n.id === page.edit ? { ...n, text } : n) : [{ id: uid(), text }, ...B.notes]);
      if (!page.edit) localStorage.removeItem('draft');
      go('notes');
    };
    return [bar(), head,
      h('div', { class: 'plate', style: 'flex:none;margin:14px 20px 22px;padding:16px 20px 12px' }, area,
        h('div', { style: 'display:flex;justify-content:flex-end;gap:8px;padding:4px 0 6px' },
          page.edit && [h('button', { class: 'flat', style: 'height:42px;padding:0 10px;color:#0B2E27', onclick: () => go('notes') }, tr('Cancel', 'Thôi')), sure(h('button', { class: 'k g s2', style: 'height:42px', 'aria-label': tr('Delete the note', 'Xóa ghi chú') }, icon('trash')), async () => { await keep(B.notes.filter(n => n.id !== page.edit)); go('notes'); })],
          h('button', { class: 'k g s2', style: 'height:42px', onclick: () => quiet(save()) }, page.edit ? tr('Save', 'Lưu') : tr('Save note', 'Lưu ghi chú')))),
      h('ul', { class: 'pg grow fade', style: 'display:block;padding-bottom:16px' }, B.notes.map(n => h('li', { class: 'it' },
        h('button', { class: 'o', onclick: () => go('notes', { edit: n.id, text: n.text }) }, h('span', { class: 'cl', style: '-webkit-line-clamp:3' }, n.text), h('span', { class: 'meta' }, `${when(n.id).day}, ${when(n.id).time}`)), copyButton(n.text)))), nav()];
  },

  async meet() {
    const { list, writing, sorting } = await call('meetings'), m = list.find(x => x.id === page.id);
    if (!m) { page = { name: 'notes', tab: 'meets' }; return pages.notes(); }
    const tab = page.tab ?? (m.file ? 'talk' : 'sum'), me = m.me.reduce((a, b) => a + b, 0), all = me + m.them.reduce((a, b) => a + b, 0) || 1, pc = Math.round(me / all * 100), top = Math.max(.1, ...m.me, ...m.them);
    if (tape.id !== m.id) { const t = tape = { id: m.id, at: 0, on: false }; t.sound = player(m.id, s => { t.on = s != null; t.at = s ?? (t.at > m.secs - 1.5 ? 0 : t.at); t.show?.(); }); }
    leave = () => { if (page.name === 'meet' && page.id === m.id) return; if (tape.id === m.id) tape = {}; t.sound.stop(); };
    const t = tape, play = from => { t.at = Math.max(0, Math.min(from, m.secs - .3)); t.on = true; t.show(); return t.sound.start(t.at).catch(() => { t.on = false; t.show(); }); };
    const ask = what => run('meet', { what, id: m.id, text: '' }), fix = v => quiet(run('fix', { id: m.id, ...v })), names = m.names ?? [];
    // one microphone for several people: the AI guesses from the words who says what
    const named = m.room && names.length > 1, by = l => named ? names[l.by - 1] : m.room ? null : side(l.me);
    /** A field in place of a text. `page.edit` says which one is open, `page.typed` keeps what it holds when the page is drawn again. */
    const edit = id => { page.edit = id; page.typed = null; again(); };
    const write = (was, label, save) => {
      const field = h('input', { class: 'in sel', id: 'typed', value: page.typed ?? was, 'aria-label': label, maxlength: 200, style: 'height:46px;flex:1;min-width:0', oninput: () => { page.typed = field.value; }, onkeydown: e => { if (e.key === 'Escape') edit(null); } });
      if (page.typed == null) { page.typed = was; requestAnimationFrame(() => field.select()); }
      return h('form', { style: 'flex:1;min-width:0;display:flex;gap:10px;align-items:center', onsubmit: async e => { e.preventDefault(); const v = field.value.trim(); if (!v) return field.focus(); page.edit = page.typed = null; if (v !== was) await save(v); again(); } }, field, h('button', { class: 'k s2', style: 'height:44px;flex:none' }, tr('Save', 'Lưu')));
    };
    const todo = (t, n) => {
      if (page.edit === `todo${n}`) return h('div', { class: 'row' }, write(t.text, tr('To-do', 'Việc cần làm'), text => fix({ todos: m.todos.map(x => x === t ? { ...x, text } : x) })));
      const act = {
        plan: () => run('hand', { what: 'plan', text: t.text }), share: () => run('hand', { what: 'share', text: t.text }), edit: () => edit(`todo${n}`),
        copy: async () => { await run('copy', { text: t.text }); toast(tr('Copied', 'Đã chép'), null, null, 1600); },
        drop: async () => { await fix({ todos: m.todos.filter(x => x !== t) }); toast(tr('To-do deleted', 'Đã xóa việc này'), tr('Undo', 'Hoàn tác'), () => fix({ todos: m.todos })); },
      };
      const list = [mobile() && ['plan', tr('Add to calendar', 'Thêm vào lịch')], mobile() && ['share', tr('Send to another app', 'Gửi sang app khác')], ['copy', tr('Copy', 'Sao chép')], ['edit', tr('Edit', 'Sửa')], ['drop', tr('Delete', 'Xóa')]].filter(Boolean);
      return h('div', { class: 'row', style: 'gap:4px' }, h('label', { style: 'flex:1;min-width:0;display:flex;align-items:center;gap:14px;cursor:pointer' }, h('input', { type: 'checkbox', class: 'ck', checked: t.done, onchange: e => fix({ todos: m.todos.map(x => x === t ? { ...x, done: e.target.checked } : x) }) }),
        h('span', { class: t.done ? 'tx did' : 'tx' }, t.text, !m.room && h('span', { class: 'sub', style: 'display:block' }, side(t.who === 'me')))),
        opens(h('button', { class: 'ib dim', style: 'margin-right:-10px' }, icon('more', 22)), tr(`Options for “${t.text}”`, `Tùy chọn cho “${t.text}”`), list, null, k => quiet(Promise.resolve(act[k]()))));
    };
    const apart = small => {
      const busy = () => { b.replaceChildren(mark(20, '#F3F6EC', true), tr('Working out who speaks', 'Đang tách người nói')); b.disabled = true; };
      const b = h('button', small ? { class: 'k g s2' } : { class: 'k g', style: 'height:46px;width:100%;margin:14px 0 8px' }, icon('who'), small ? tr('Sort speakers again', 'Tách lại người nói') : S.ai ? tr('Tell speakers apart with AI', 'Tách người nói bằng AI') : tr('Turn on AI to tell speakers apart', 'Bật AI để tách người nói'));
      b.onclick = async () => {
        if (!S.ai) return go('ai', { back: page });
        busy(); await quiet(ask('who')); if (page.name === 'meet' && page.id === m.id) again();
      };
      if (sorting.includes(m.id)) busy();
      return b;
    };
    const sumBtn = h('button', { class: 'k g', style: 'height:46px;width:100%;margin:14px 0 6px', onclick: async () => {
      if (!S.ai) return go('ai', { back: page });
      sumBtn.replaceChildren(mark(20, '#F3F6EC', true), tr('Summarizing', 'Đang tóm tắt')); sumBtn.disabled = true;
      await quiet(ask('sum')); again();
    } }, icon('write'), S.ai ? tr('Summarize with AI', 'Tóm tắt bằng AI') : tr('Turn on AI to summarize', 'Bật AI để tóm tắt'));
    const about = m.file ? tr('Ask about this recording', 'Hỏi về bản ghi này') : tr('Ask about this meeting', 'Hỏi về cuộc họp này'), q = h('input', { class: 'in sel', placeholder: about, 'aria-label': about, style: 'height:50px' });
    const sum = () => [
      m.room ? [h('div', { class: 'sub', style: 'margin-top:14px' }, long(m.secs)), h('div', { class: 'wv', 'aria-hidden': 'true', style: 'height:48px;margin:4px 6px' }, m.me.map(a => h('i', { style: `width:5px;border-radius:2px;background:#F3F6EC;height:${Math.round(3 + a / top * 42)}px` })))] : [
      h('div', { style: 'margin-top:14px;display:flex;justify-content:space-between;font-size:14px;line-height:18px' }, h('span', { style: 'font-weight:650' }, tr(`You spoke ${pc}%`, `Bạn nói ${pc}%`)), h('span', { class: 'sub' }, long(m.secs))),
      h('div', { class: 'wv', role: 'img', 'aria-label': tr(`You spoke ${pc}%, the other side ${100 - pc}%`, `Bạn nói ${pc}%, bên kia ${100 - pc}%`), style: 'height:84px;margin:4px 6px' }, m.me.map((a, n) => h('span', { style: 'display:flex;flex-direction:column;width:5px;height:84px' },
        h('span', { style: 'height:42px;display:flex;align-items:flex-end' }, h('i', { style: `width:5px;border-radius:2px 2px 0 0;background:#F3F6EC;height:${Math.round(2 + a / top * 38)}px` })), h('i', { style: `width:5px;border-radius:0 0 2px 2px;background:#4FAE92;height:${Math.round(2 + m.them[n] / top * 38)}px` })))),
      h('div', { style: 'font-size:14px;line-height:18px;font-weight:650;color:#9AD9C2' }, tr(`The other side spoke ${100 - pc}%`, `Bên kia nói ${100 - pc}%`))],
      m.summary ? h('p', { class: 'd sel', style: `margin:18px 0 14px;font-size:${m.summary.length > 140 ? 19 : 25}px;line-height:1.24;font-weight:700;letter-spacing:-.015em;text-wrap:pretty` }, m.summary) : sumBtn,
      m.todos.map(todo),
      (page.asked ?? []).map(a => h('div', { style: 'margin-top:14px' }, h('p', { style: 'font-weight:650;margin-bottom:6px' }, a.q), h('div', { class: 'msg' }, a.a ?? tr('Looking…', 'Đang tìm…'))))];
    // two people sit on two sides; more of them are told apart by colour
    const COLORS = ['#9AD9C2', '#FFE23D', '#FFB09C', '#B9D4FF', '#E7C6FF', '#F3F6EC'], right = l => m.room ? names.length === 2 && l.by === 2 : l.me;
    const rename = k => [[...names.map((n, i) => [i + 1, n]), ['edit', tr(`Rename ${names[k - 1]}…`, `Đổi tên ${names[k - 1]}…`)]], k];
    const speaker = (l, n) => named && by(l) ? opens(h('button', { class: 'who', style: `color:${right(l) ? '#0B2E27' : COLORS[(l.by - 1) % COLORS.length]}` }, h('span', { class: 'one' }, by(l)), icon('down', 14)), tr('Speaker', 'Người nói'), ...rename(l.by), v => v === 'edit' ? edit(`name${l.by}`) : fix({ line: [n, v] })) : h('span', {}, by(l) ?? '');
    const lines = () => [m.room && !m.busy && m.lines.length > 0 && (named ? h('p', { class: 'sub', style: 'margin-top:12px' }, tr('The AI guessed who speaks from the words, so it can be wrong. Tap a name to change it.', 'AI đoán người nói dựa vào nội dung nên có thể nhầm. Chạm vào tên để sửa.')) : names.length ? h('p', { class: 'sub', style: 'margin-top:12px' }, tr(`Only one speaker was found: ${names[0]}.`, `Chỉ thấy một người nói: ${names[0]}.`)) : apart()),
      h('div', { style: 'display:flex;flex-direction:column;gap:12px;padding-top:14px' }, m.lines.map((l, n) => h('div', { class: 'bub sel', style: right(l) ? 'align-self:flex-end;background:#F3F6EC;color:#0B2E27' : 'align-self:flex-start;background:#06302A' },
        h('div', { style: 'display:flex;justify-content:space-between;align-items:center;gap:16px;font-size:13px;line-height:17px;font-weight:650' }, speaker(l, n), m.audio ? h('button', { class: 'at', 'aria-label': tr(`Play from ${clock(l.at)}`, `Nghe từ ${clock(l.at)}`), onclick: () => play(l.at) }, icon('play', 13), clock(l.at)) : h('span', { style: 'font-weight:500' }, clock(l.at))), h('div', { style: 'margin-top:3px;font-size:15px;line-height:20px' }, l.text))))];
    const deck = () => {
      const key = h('button', { class: 'k s', style: 'flex:none;width:46px;height:44px;padding:0', onclick: () => t.on ? t.sound.stop() : play(t.at) });
      const time = h('span', { class: 'sub', style: 'flex:none;font-weight:600;font-variant-numeric:tabular-nums' }), where = h('input', { type: 'range', class: 'seek', min: 0, max: m.secs, step: 1, 'aria-label': tr('Position', 'Vị trí'), oninput: () => { held = true; put(+where.value); }, onchange: () => { held = false; if (t.on) play(+where.value); else { t.at = +where.value; t.show(); } } });
      let held = false, on;
      const put = s => { where.style.setProperty('--p', s / m.secs); where.setAttribute('aria-valuetext', clock(s)); time.textContent = `${clock(s)} / ${clock(m.secs)}`; };
      t.show = () => {
        if (on !== t.on) { on = t.on; key.replaceChildren(icon(on ? 'hold' : 'play', 22)); key.setAttribute('aria-label', on ? tr('Pause', 'Tạm dừng') : tr('Play the recording', 'Nghe lại')); }
        if (!held) { where.value = t.at; put(t.at); }
        // the line that is being said
        const n = on ? m.lines.findLastIndex(l => l.at <= t.at + .2) : -1;
        document.querySelectorAll('.bub').forEach((e, i) => e.classList.toggle('now', i === n));
      };
      requestAnimationFrame(() => t.show()); t.show();
      return h('div', { class: 'rec', style: `flex:none;margin:10px 20px ${S.ai && m.lines.length && tab === 'sum' ? 0 : 20}px;height:58px;border-radius:19px;padding:0 16px 4px 10px;display:flex;align-items:center;gap:14px` }, key, where, time);
    };
    const all_ = m.lines.map(l => `${m.file ? '' : `[${clock(l.at)}] `}${by(l) ? by(l) + ': ' : ''}${l.text}`).join('\n'), naming = tab === 'talk' && named && /^name/.test(page.edit ?? '') && +page.edit.slice(4);
    return [bar(() => go('notes', { tab: 'meets' }), called(m), copyButton(m.summary ? `${m.summary}\n${m.todos.map(t => `- ${t.text}${m.room ? '' : ` (${side(t.who === 'me')})`}`).join('\n')}\n\n${all_}` : all_, undefined, 'ib')),
      h('div', { style: 'flex:none;padding:0 20px' }, segs([['sum', tr('Summary', 'Tóm tắt')], ['talk', tr('Transcript', 'Lời thoại')]], tab, t => go('meet', { ...page, tab: t, edit: null }))),
      naming && h('div', { style: 'flex:none;display:flex;padding:16px 20px 2px' }, write(names[naming - 1], tr('Name of the speaker', 'Tên người nói'), v => fix({ names: names.map((x, i) => i === naming - 1 ? v.slice(0, 40) : x) }))),
      h('div', { class: 'pg grow', style: 'display:block;padding-bottom:16px' },
        (m.error || !m.busy && !m.lines.length) && h('p', { class: 'msg', style: 'margin-top:12px' }, m.error || tr('Nobody was heard speaking.', 'Không nghe thấy ai nói.')),
        m.busy ? h('div', { class: 'empty', style: `align-items:flex-start${m.file ? ';height:calc(100% - 70px)' : ''}` }, mark(48, '#F3F6EC', true), h('p', { class: 'h', role: 'status', 'data-stage': m.id }, stage(m.id, writing[m.id], m.file)), h('p', { class: 'sub' }, !m.secs ? tr('You can carry on with other things.', 'Bạn cứ làm việc khác.') : tr(`The recording is ${long(m.secs)} long. You can carry on with other things. If BlitzFlow is closed, it goes on from here the next time.`, `Bản ghi ${long(m.secs)}. Bạn cứ làm việc khác. Nếu app bị tắt, lần mở sau sẽ viết tiếp.`))) : tab === 'sum' ? sum() : lines(),
        (!m.busy || m.file) && h('div', { style: 'display:flex;flex-wrap:wrap;gap:12px 8px;margin-top:18px' },
          !m.busy && !m.lines.length && h('button', { class: 'k g s2', onclick: async () => { quiet(ask('again')); setTimeout(again, 200); } }, tr('Recognize again', 'Nhận dạng lại')),
          tab === 'talk' && S.ai && m.room && names.length > 0 && apart(true),
          sure(h('button', { class: 'k g s2' }, icon('trash'), m.busy ? tr('Stop and delete', 'Dừng và xóa') : m.file ? tr('Delete recording', 'Xóa bản ghi') : tr('Delete meeting', 'Xóa cuộc họp')), async () => { await ask('delete'); go('notes', { tab: 'meets' }); }))),
      m.audio && !m.busy && deck(),
      S.ai && m.lines.length > 0 && tab === 'sum' && h('form', { style: 'flex:none;padding:10px 20px 20px;display:grid;grid-template-columns:minmax(0,1fr) 54px;gap:10px;align-items:start', onsubmit: async e => {
        e.preventDefault();
        const text = q.value.trim(); if (!text) return;
        const a = { q: text }; page.asked = [...page.asked ?? [], a];
        again();
        a.a = await call('meet', { what: 'ask', id: m.id, text }).catch(String);
        if (page.name === 'meet') again();
      } }, q, h('button', { class: 'k', 'aria-label': tr('Send the question', 'Gửi câu hỏi'), style: 'height:46px;padding:0' }, icon('send', 24)))];
  },

  async words() {
    const tab = page.tab ?? 'dict', head = h('div', { style: 'flex:none;padding:0 20px' }, segs([['dict', tr('Dictionary', 'Từ điển')], ['snips', tr('Snippets', 'Đoạn tắt')]], tab, t => go('words', { tab: t })));
    const keep = async (what, list) => { await run('put', { what, list }); B[what] = list; again(); };
    const label = 'display:flex;flex-direction:column;gap:6px;font-size:14px;line-height:18px;font-weight:600';
    if (tab === 'dict') {
      const a = h('input', { class: 'in', placeholder: tr('get hub', 'đíp loi'), style: 'height:48px;font-weight:400' }), b = h('input', { class: 'in', placeholder: tr('GitHub', 'deploy'), style: 'height:48px;font-weight:400' });
      return [bar(), head, h('form', { style: 'flex:none;padding:12px 20px;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) 50px;gap:10px;align-items:end', onsubmit: async e => {
        e.preventDefault();
        const to = b.value.trim(), from = a.value.trim();
        if (!to) return b.focus();
        await quiet(keep('dict', [{ from, to }, ...B.dict.filter(p => p.to !== to || p.from !== from)]));
      } }, h('label', { style: label }, tr('It hears', 'Nghe được'), a), h('label', { style: label }, tr('It writes', 'Viết thành'), b), h('button', { class: 'k', 'aria-label': tr('Add word', 'Thêm từ'), style: 'height:44px;margin-bottom:5px;padding:0' }, icon('plus', 22))),
      h('ul', { class: 'pg grow fade', style: 'display:block;padding-bottom:16px' }, B.dict.map((p, n) => h('li', { class: 'row', style: 'min-height:56px;gap:8px' },
        h('span', { class: 'one', style: 'width:104px;flex:none;color:var(--fg2)' }, p.from || tr('a name', 'tên riêng')), h('span', { style: 'flex:1;min-width:0;display:flex' }, h('span', { class: 'k s d', style: 'cursor:default;max-width:100%;height:38px;margin-bottom:4px;padding:0 14px;font-size:18px;font-weight:800;font-stretch:106%;letter-spacing:-.015em' }, h('span', { class: 'one' }, p.to))),
        h('button', { class: 'ib dim', 'aria-label': tr(`Delete ${p.to}`, `Xóa ${p.to}`), onclick: () => quiet(keep('dict', B.dict.filter((_, j) => j !== n))) }, icon('close', 18)))),
        !B.dict.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, tr('Add people, projects and jargon you often mention, and BlitzFlow will listen for them. Leave the first box empty if only the spelling matters.', 'Thêm tên người, tên dự án, từ tiếng Anh hay dùng. BlitzFlow sẽ chú ý nghe những từ này. Để trống ô đầu nếu chỉ cần nhớ cách viết.'))), nav()];
    }
    if (page.edit != null) {
      const p = B.snips[page.edit] ?? { from: '', to: '' }, a = h('input', { class: 'in', value: p.from, placeholder: tr('my address', 'số tài khoản'), style: 'height:48px;font-weight:400' }), b = h('textarea', { class: 'in sel', placeholder: tr('The text to paste', 'Đoạn chữ sẽ được dán ra'), style: 'height:190px;padding:12px 14px;resize:none;font-weight:400;line-height:22px', value: p.to });
      return [bar(() => go('words', { tab }), tr('Snippets', 'Đoạn tắt')), h('form', { class: 'pg', style: 'gap:16px;padding-bottom:20px', onsubmit: async e => {
        e.preventDefault();
        const n = { from: a.value.trim(), to: b.value.trim() };
        if (!n.from) return a.focus(); if (!n.to) return b.focus();
        const list = [...B.snips]; list.splice(page.edit, page.edit < list.length ? 1 : 0, n);
        page = { name: 'words', tab }; await quiet(keep('snips', list));
      } }, h('label', { style: label + ';margin-top:8px' }, tr('When you say', 'Khi nói'), a), h('label', { style: label }, tr('It pastes', 'Thì dán'), b), h('span', { style: 'flex:1' }), h('button', { class: 'k', style: 'height:50px;flex:none;margin-bottom:6px' }, tr('Save', 'Lưu')),
        B.snips[page.edit] && sure(h('button', { type: 'button', class: 'k g', style: 'height:46px;flex:none' }, icon('trash'), tr('Delete', 'Xóa')), () => { const n = page.edit; page = { name: 'words', tab }; quiet(keep('snips', B.snips.filter((_, j) => j !== n))); }))];
    }
    return [bar(), head, h('ul', { class: 'pg grow', style: 'display:block;margin-top:14px' }, B.snips.map((p, n) => h('li', { style: 'border-top:1px solid var(--ln);padding:11px 0 12px' },
      h('button', { class: 'k s d', style: 'height:36px;padding:0 13px;font-size:18px;font-weight:750;max-width:100%', onclick: () => go('words', { tab, edit: n }) }, h('span', { class: 'one' }, p.from)), h('p', { class: 'cl sub', style: 'margin-top:10px;font-size:15px;line-height:20px' }, p.to))),
      !B.snips.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, tr('Say a few words to paste a longer text. For example, “my address” can paste your full address.', 'Nói một cụm ngắn, dán ra cả đoạn dài. Ví dụ nói “địa chỉ nhà” để dán địa chỉ đầy đủ.'))),
      h('div', { style: 'flex:none;padding:8px 20px 10px' }, h('button', { class: 'k g', style: 'width:100%;height:46px', onclick: () => go('words', { tab, edit: B.snips.length }) }, icon('plus'), tr('Add a snippet', 'Thêm đoạn tắt'))), nav()];
  },

  async write() {
    const tab = page.tab ?? 'tidy', body = await writeTabs[tab]();
    return [bar(), h('div', { style: 'flex:none;padding:0 20px' }, segs([['tidy', tr('Clean-up', 'Làm gọn')], ['tone', tr('Tone', 'Giọng')], ['tpl', tr('Templates', 'Mẫu')]], tab, t => go('write', { tab: t }))), ...body, nav()];
  },

  async stats() {
    const s = await call('stats'), days = s.days, f = n => n === 0 ? 0 : n < 300 ? 1 : n < 600 ? 2 : n < 900 ? 3 : 4;
    const name = i => i === 29 ? tr('Today', 'Hôm nay') : date(new Date(days[i][0] + 'T00:00'));
    const label = h('span', { style: 'font-weight:650', 'aria-live': 'polite' }, `${name(29)}, ${count(days[29][1])}`), colors = ['#F3F6EC', '#9AD9C2', '#4FAE92', '#24806A'];
    const total = num(s.total);
    const cells = days.map(([d, n], i) => h('button', { class: `dk l${f(n)}${i === 29 ? ' on' : ''}`, style: 'height:36px', 'aria-label': `${name(i)}, ${count(n)}`, onclick: e => { cells.forEach(c => c.classList.remove('on')); e.currentTarget.classList.add('on'); label.textContent = `${name(i)}, ${count(n)}`; } }, String(+d.slice(8))));
    const fact = (a, b) => h('div', {}, h('dt', { class: 'sub' }, a), h('dd', { class: 'd', style: 'font-size:22px;line-height:28px;font-weight:750;letter-spacing:-.015em' }, b));
    return [bar(() => go('home'), tr('Statistics', 'Thống kê')), h('div', { class: 'pg grow', style: 'display:block;padding-bottom:18px' },
      h('p', { class: 'd', style: `margin-left:-3px;font-size:${Math.min(77, Math.floor(420 / Math.max(total.length, 4)))}px;line-height:1;font-weight:900;font-stretch:125%;letter-spacing:-.022em` }, total), h('p', { style: 'margin-top:4px;font-size:18px;line-height:24px;font-weight:500' }, tr('words you spoke instead of typing', 'từ bạn đã nói thay vì gõ')),
      h('div', { style: 'display:flex;align-items:center;justify-content:space-between;height:24px;margin:14px 0 8px;font-size:14px' }, label, h('span', { class: 'sub', style: 'display:flex;align-items:center;gap:4px' }, tr('Less', 'Ít'), [0, 1, 2, 3, 4].map(i => h('i', { class: `l${i} sq`, style: 'width:12px;height:12px;border-radius:3px' })), tr('More', 'Nhiều'))),
      h('div', { style: 'display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:12px 7px' }, cells),
      h('dl', { style: 'margin-top:20px;display:grid;grid-template-columns:1fr 1fr;column-gap:20px;border-top:1px solid var(--ln);padding-top:10px' }, fact(tr('Speaking speed', 'Tốc độ nói'), s.per_minute ? `${s.per_minute} ${tr('words/min', 'từ/phút')}` : tr('None yet', 'Chưa có')), fact(tr('Daily streak', 'Dùng liên tục'), tr(s.streak === 1 ? '1 day' : `${s.streak} days`, `${s.streak} ngày`))),
      s.apps.length > 0 && h('ul', { 'aria-label': tr('Where you talk the most', 'Nói nhiều nhất ở'), style: 'margin-top:12px;border-top:1px solid var(--ln);padding-top:12px;display:flex;gap:4px;font-size:14px;line-height:18px' }, s.apps.map(([a, p], i) => h('li', { style: `flex:${Math.max(p, 14)};min-width:0` }, h('span', { style: `display:block;height:16px;border-radius:5px;margin-bottom:6px;background:${colors[i]}` }), h('span', { class: 'one', style: 'display:block' }, a || tr('Unknown', 'Không rõ')), h('strong', { style: 'font-weight:650' }, `${p}%`)))))];
  },

  async settings() {
    const mics = mobile() ? [] : await call('mics').catch(() => []), hint = h('p', { class: 'sub', style: 'min-height:19px;margin:12px 0 10px' }, B.os === 'windows' ? tr('Click a row, then press the new keys.', 'Bấm một dòng rồi nhấn phím mới.') : tr('Hold the keys to talk, let go to paste.', 'Giữ phím để nói, thả để dán.'));
    const ROWS = [['Tab', 'QWERTYUIOP'], ['CapsLock', 'ASDFGHJKL'], ['Shift', 'ZXCVBNM', 'Shift'], ['Ctrl', 'Win', 'Alt', 'Space', 'Alt', 'Win', 'Ctrl']];
    const wide = { Tab: 1.5, CapsLock: 1.8, Shift: 2.2, Space: 5.4, Ctrl: 1.4, Win: 1.2, Alt: 1.2 };
    const caps = ROWS.map(r => r.flatMap(k => k.length > 1 && k === k.toUpperCase() && !wide[k] ? [...k] : [k]));
    const board = h('div', { class: 'rec', 'aria-hidden': 'true', style: 'flex:none;border-radius:18px;padding:9px 9px 13px;display:flex;flex-direction:column;gap:6px' }, caps.map(r => h('div', { style: 'display:flex;gap:4px' }, r.map(k => h('span', { class: 'mk1', 'data-k': k, style: `flex:${wide[k] ?? 1} 0 0;height:17px` })))));
    const shine = which => { const n = new Set(); board.querySelectorAll('[data-k]').forEach(e => { const y = keys(which).includes(e.dataset.k) && !n.has(e.dataset.k); if (y) n.add(e.dataset.k); e.classList.toggle('hi', y); }); };
    const rows = [['hold', tr('Hold to talk', 'Giữ để nói')], ['hands_free', tr('Hands-free', 'Rảnh tay')], ['command', tr('Give the AI a command', 'Ra lệnh cho AI')], ['paste_last', tr('Paste the last text again', 'Dán lại câu cuối')]].map(([w, t]) => h('button', { class: 'row', style: 'width:100%;border:0;border-top:1px solid var(--ln);background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onfocus: () => shine(w), onclick: async e => {
      shine(w);
      if (B.os !== 'windows') return;
      const b = e.currentTarget.lastChild, old = [...b.childNodes];
      b.replaceChildren(h('span', { class: 'sub' }, tr('Press the keys…', 'Nhấn phím…')));
      try { const k = await call('ask_keys'); if (await set({ binds: { ...S.binds, [w]: k } })) return again(); } catch (x) { fail(x); }
      b.replaceChildren(...old);
    } }, h('span', { class: 't' }, t, w === 'hold' && h('span', { class: 'sub' }, tr('Press twice to talk without holding, once more to paste.', 'Bấm hai lần để khỏi giữ, bấm lần nữa để dán.'))), h('span', { style: 'display:flex;gap:5px' }, keys(w).map(k => h('kbd', { class: 'k s g', style: 'height:29px;margin-bottom:4px;padding:0 9px;font-size:13px;white-space:nowrap' }, nice(k))))));
    shine('hold');
    const days = [['0', tr('Don’t keep', 'Không giữ')], ['7', tr('7 days', '7 ngày')], ['30', tr('30 days', '30 ngày')]], texts = [['7', tr('7 days', '7 ngày')], ['30', tr('30 days', '30 ngày')], ['365', tr('1 year', '1 năm')], ['0', tr('Forever', 'Mãi mãi')]];
    return [bar(() => go('home'), tr('Settings', 'Cài đặt')), h('div', { class: 'pg grow', style: 'display:block;padding-bottom:20px' },
      fresh() && upRow(), mobile() ? perms() : [board, hint, rows],
      !mobile() && choose(tr('Microphone', 'Micro'), [['', tr('System default', 'Theo máy')], ...mics.map(m => [m, m])], S.mic, v => set({ mic: v })),
      choose(tr('App language', 'Ngôn ngữ app'), [['en', 'English'], ['vi', 'Tiếng Việt']], S.ui, v => set({ ui: v }).then(again)),
      h('button', { class: 'row go', onclick: () => go('langs') }, h('span', { class: 't' }, tr('Spoken languages', 'Ngôn ngữ nói')), h('span', { class: 'sub one', style: 'max-width:180px' }, S.langs.map(named).join(', ')), icon('next', 18)),
      h('button', { class: 'row go', onclick: () => go('speech') }, h('span', { class: 't' }, tr('Speech recognition', 'Nhận dạng giọng nói')), h('span', { class: 'sub one', style: 'max-width:180px' }, S.cloud ? 'OpenRouter' : tr('On this device', 'Trên máy này')), icon('next', 18)),
      h('button', { class: 'row go', onclick: () => go('ai', { back: page }) }, h('span', { class: 't' }, 'AI', h('span', { class: 'sub' }, tr('Edits, templates, meeting summaries', 'Sửa chữ, mẫu, tóm tắt cuộc họp'))), h('span', { class: 'sub one', style: 'max-width:150px' }, S.ai ? source() : tr('Off', 'Tắt')), icon('next', 18)),
      hasKey(ROUTER) && costRow(),
      h('button', { class: 'row go', onclick: () => go('welcome', { again: true }) }, h('span', { class: 't' }, tr('How to use BlitzFlow', 'Cách dùng BlitzFlow')), icon('next', 18)),
      !mobile() && toggle(tr('Button at the screen edge', 'Nút ở cạnh màn hình'), S.show_dock, v => set({ show_dock: v }), tr('Move the pointer to the edge and it slides out. Drag it to another edge.', 'Đưa chuột sát cạnh để nút trượt ra. Kéo nút để đổi cạnh.')),
      toggle(tr('Automatic updates', 'Tự cập nhật'), S.auto_update, v => set({ auto_update: v }), B.os === 'windows' ? tr('Downloads in the background, installs while you are away.', 'Tải ngầm và cài khi bạn không dùng máy.') : tr('Looks for new versions and tells you here.', 'Tự xem có bản mới và báo ở đây.')),
      !mobile() && toggle(tr('Start with the computer', 'Mở cùng máy'), S.autostart, async (v, e) => { if (!await set({ autostart: v })) e.checked = !v; }),
      choose(tr('Keep recordings', 'Giữ bản ghi âm'), days, String(S.audio_days), v => set({ audio_days: +v })), choose(tr('Keep text', 'Giữ chữ'), texts, String(S.text_days), v => set({ text_days: +v })),
      !fresh() && upRow(), h('p', { class: 'sub', style: 'border-top:1px solid var(--ln);padding-top:12px' }, S.cloud ? tr('Your recordings are sent to OpenRouter to be turned into text.', 'Bản ghi âm được gửi tới OpenRouter để viết ra chữ.') : tr('Speech is recognized right on your device and is never sent anywhere.', 'Tiếng nói được nhận dạng ngay trên máy, không gửi đi đâu.')))];
  },

  async cost() {
    const bill = await call('ai_bill'), wait = h('p', { class: 'sub', style: 'margin-top:12px', role: 'status' }, hasKey(ROUTER) ? tr('Asking OpenRouter…', 'Đang hỏi OpenRouter…') : tr('No OpenRouter key yet. This is BlitzFlow’s own count.', 'Chưa có khóa OpenRouter. Đây là số app tự đếm.'));
    const big = h('p', { class: 'd', style: 'margin-left:-2px;font-size:54px;line-height:1.05;font-weight:900;font-stretch:112%;letter-spacing:-.03em;overflow-wrap:anywhere' }), facts = h('dl', { class: 'facts' });
    const fact = (a, b) => h('div', {}, h('dt', { class: 'sub' }, a), h('dd', { class: 'd' }, b));
    const show = a => { big.textContent = money(a.month); facts.replaceChildren(fact(tr('Today', 'Hôm nay'), money(a.today)), fact(tr('All time', 'Từ trước tới nay'), money(a.total)), ...a.left == null ? [] : [fact(tr('Limit left', 'Hạn mức còn lại'), money(a.left))]); };
    show(bill);
    if (hasKey(ROUTER)) quiet(account(true).then(a => { show(a); const at = new Date(Date.UTC(2026, 0, 1)).getHours(); wait.textContent = tr(`What OpenRouter charged this key, also from other apps. A new day starts at ${at}:00.`, `OpenRouter tính cho khóa này, kể cả khi bạn dùng khóa ở app khác. Ngày mới bắt đầu lúc ${at} giờ.`); }, e => { wait.textContent = tr(`${e} This is BlitzFlow’s own count.`, `${e} Đây là số app tự đếm.`); }));
    const name = id => (models ?? []).concat(voices ?? []).find(m => m.id === id)?.name ?? id.split('/').pop();
    return [bar(() => go(page.back?.name ?? 'settings', page.back), tr('AI cost', 'Chi phí AI')), h('div', { class: 'pg grow', style: 'display:block;padding-top:10px;padding-bottom:20px' },
      big, h('p', { style: 'margin-top:4px;font-size:18px;line-height:24px;font-weight:500' }, tr('this month', 'tháng này')), wait, facts,
      h('h2', { class: 'h2', style: 'margin:22px 0 8px' }, tr('By model', 'Theo model')),
      bill.models.map(([id, s]) => h('div', { class: 'row' }, h('span', { class: 't' }, h('span', { class: 'one', style: 'display:block' }, name(id)), h('span', { class: 'sub' }, tr(s.calls === 1 ? '1 use' : `${num(s.calls)} uses`, `${num(s.calls)} lần`))), h('strong', { class: 'usd' }, money(s.usd)))),
      h('p', { class: 'sub', style: 'border-top:1px solid var(--ln);padding-top:12px' }, bill.models.length ? tr('Only counts what BlitzFlow used since version 0.1.4. Answers that came too late may still be charged without showing up here.', 'Chỉ đếm các lần dùng trong BlitzFlow từ bản 0.1.4. Câu AI trả lời quá chậm có thể vẫn bị tính tiền mà không có ở đây.') : tr('Nothing yet. Every use of AI since version 0.1.4 shows up here.', 'Chưa có lần nào. App đếm từ bản 0.1.4, mỗi lần dùng AI sẽ hiện ở đây.')))];
  },

  /** Where speech becomes text: on this device, or through OpenRouter. */
  async speech() {
    tongues = await call('langs', { what: 'state', code: '' });
    page.langs = ended => { if (ended) go('speech', { from: page.from }); else { const p = document.querySelector('progress.wide'); if (p) { p.value = tongues.pct; p.previousSibling.textContent = coming(); } } };
    const side = page.side ?? (S.cloud ? 'cloud' : 'here'), size = `${Math.round(tongues.local / 1e6)} MB`, can = ['windows', 'android'].includes(B.os), text = t => h('p', { style: 'margin:0 0 16px;font-size:16px;line-height:23px;text-wrap:pretty' }, t);
    const coming = () => tr(`Downloading TinyASR, ${tongues.pct}%`, `Đang tải TinyASR, ${tongues.pct}%`), tiny = (sub, button) => h('div', { class: 'row', style: 'border-bottom:1px solid var(--ln)' }, h('span', { class: 't' }, 'TinyASR', h('span', { class: 'sub' }, sub)), button);
    const mb = n => `${Math.round(n / 1e6)} MB`, back = async () => { try { tongues = await call('langs', { what: 'restore', code: '' }); } catch (e) { return fail(e); } go('speech', { from: page.from, side: 'here' }); };
    // looking at the other side changes nothing while a key or a download is still needed
    const turn = async v => {
      if (v === 'cloud' && hasKey(ROUTER) && !S.cloud && !await cloudOn()) return;
      if (v === 'here' && S.cloud && !S.no_local && !await set({ cloud: false })) return;
      go('speech', { from: page.from, side: v });
    };
    const busy = tongues.loading === '*' && [h('p', { role: 'status', style: 'margin-bottom:12px;font-size:18px;font-weight:600' }, coming()), h('progress', { class: 'wide', max: 100, value: tongues.pct, 'aria-label': tr('Downloading', 'Đang tải') }), text(hasKey(ROUTER) ? tr('OpenRouter keeps doing the work until the download ends.', 'OpenRouter vẫn làm việc cho tới khi tải xong.') : tr('You can talk as soon as the download ends.', 'Tải xong là nói được ngay.'))];
    const here = () => [busy || text(tr('TinyASR turns your speech into text right on this device. It is free, works offline, and nothing is sent anywhere.', 'TinyASR viết lời nói ra chữ ngay trên máy này. Miễn phí, không cần mạng, không gửi gì đi đâu.')),
      !busy && (S.no_local ? tiny(tr('You deleted it from this device.', 'Bạn đã xóa khỏi máy này.'), h('button', { class: 'k s2', style: 'height:42px;margin-bottom:4px;flex:none', disabled: !!tongues.loading, onclick: back }, icon('down'), tr(`Download ${mb(tongues.back)}`, `Tải ${mb(tongues.back)}`)))
        : tiny(tr(`Takes ${size}.`, `Chiếm ${size}.`) + (can ? tr(' To delete it, switch to OpenRouter first.', ' Muốn xóa thì chuyển sang OpenRouter trước.') : '')))];
    const cloud = () => [busy, text(tr('Larger models, for a price. Everything you record, meetings and audio files included, is sent to OpenRouter and the company that runs the model.', 'Model lớn hơn, có tính tiền. Mọi thứ bạn ghi, kể cả cuộc họp và file ghi âm, được gửi tới OpenRouter và công ty chạy model.')),
      !hasKey(ROUTER) && [keyBox(ROUTER, 'OpenRouter', async () => { if (await cloudOn()) go('speech', { from: page.from }); else again(); }), h('p', { class: 'sub', style: 'margin:10px 0 16px' }, tr('Paste your key to switch. You can create one at openrouter.ai/keys.', 'Dán khóa để chuyển sang. Tạo khóa ở openrouter.ai/keys.'))],
      S.cloud && !busy && (S.no_local ? tiny(tr('Deleted. If OpenRouter can’t be reached, the recording is kept so you can try again.', 'Đã xóa. Khi không kết nối được OpenRouter, bản ghi được giữ lại để thử lại.')) : tiny(tr(`Steps in when OpenRouter can’t be reached. Takes ${size}.`, `Làm thay khi không kết nối được OpenRouter. Chiếm ${size}.`), can && sure(h('button', { class: 'k g s2', style: 'height:42px;margin-bottom:4px;flex:none', 'aria-label': tr('Delete TinyASR', 'Xóa TinyASR') }, icon('trash'), tr('Delete', 'Xóa')), async () => {
        try { await call('langs', { what: 'forget', code: '' }); toast(tr(`Deleted TinyASR and freed ${size}.`, `Đã xóa TinyASR, trống thêm ${size}.`)); } catch (e) { fail(e); }
        again();
      }))),
      chooser('speech', {
        load: async () => voices ??= await call('speech_models'), now: () => S.stt.model, take: m => set({ stt: { model: m.id, terms: m.terms, times: m.times } }),
        sorts: [['popular', tr('Most used', 'Dùng nhiều')], ['cheap', tr('Cheapest', 'Rẻ nhất')], ['new', tr('Newest', 'Mới nhất')]],
        order: (l, by) => by === 'popular' ? l : [...l].sort((a, b) => by === 'new' ? b.made - a.made : (a.hour ?? 1e9) - (b.hour ?? 1e9)),
        cells: (m, on) => [h('span', { class: 'n' }, modelName(m), h('span', { class: 'sub' }, on ? h('b', {}, tr('In use', 'Đang dùng')) : m.id.split('/')[0], m.best && tr(' · suggested', ' · nên dùng'))), h('span', { class: m.hour == null ? 'sub' : 'usd', style: 'margin:0' }, m.hour == null ? tr('by length of text', 'tính theo chữ') : m.hour ? usd(m.hour) : tr('Free', 'Miễn phí'))],
        head: ['Model', tr('Price for an hour of speech', 'Giá một giờ nói')],
      })];
    return [bar(() => go(page.from ?? 'settings'), tr('Speech recognition', 'Nhận dạng giọng nói')), h('div', { style: 'flex:none;padding:0 20px 4px' }, segs([['here', tr('On this device', 'Trên máy này')], ['cloud', 'OpenRouter']], side, turn)),
      h('div', { class: 'pg grow', style: 'display:block;padding-top:16px;padding-bottom:20px' }, side === 'here' ? here() : cloud())];
  },

  async ai() {
    const from = S.ai_from, body = from === 'api' ? apiPart() : planPart(from);
    const pickFrom = async v => {
      if (!await set({ ai_from: v })) return;
      again();
      if (S.ai) offUnless(v === 'api' ? hasKey() && S.model : await plan(v).then(() => true, () => false));
    };
    return [bar(() => go(page.back?.name ?? 'settings', page.back), 'AI'), h('div', { class: 'pg grow', style: 'display:block;padding-bottom:20px' },
      toggle(tr('Let AI edit before pasting', 'Cho AI sửa trước khi dán'), S.ai, async (v, e) => { if (v ? !await turnOn() : !await set({ ai: false })) { e.checked = !v; return; } await pause(140); if (page.name === 'ai') again(); },
        S.ai ? tr(`Text is sent to ${source()}. After ${seconds()} seconds, the version made on your device is pasted.`, `Chữ được gửi tới ${source()}. Quá ${seconds()} giây thì dán bản làm trên máy.`) : tr('Off: your words are pasted right away and nothing is sent.', 'Đang tắt: nói xong dán luôn, không gửi gì ra ngoài.')),
      !mobile() && segs([['claude', tr('Claude plan', 'Gói Claude')], ['codex', tr('Codex plan', 'Gói Codex')], ['api', 'API']], from, pickFrom), body)];
  },

  async langs() {
    tongues = await call('langs', { what: 'state', code: '' });
    const mb = n => `${Math.round(n / 1e6)} MB`, list = h('ul', { class: 'grow', style: 'padding-bottom:20px' });
    const row = l => h('li', { class: 'row', style: 'min-height:54px', 'data-code': l.code }, h('span', { class: 't' }, tongue(l.code)),
      tongues.loading === l.code ? [h('span', { class: 'sub' }, `${tongues.pct}%`), h('progress', { max: 100, value: tongues.pct, 'aria-label': tr('Downloading ', 'Đang tải ') + tongue(l.code) })]
        : l.on ? tongues.all.filter(x => x.on).length > 1 && sure(h('button', { class: 'k s g', style: 'height:36px;margin-bottom:4px;padding:0 12px;flex:none', 'aria-label': tr('Remove ', 'Bỏ ') + tongue(l.code) }, icon('trash')), async () => { try { tongues = await call('langs', { what: 'drop', code: l.code }); show(); } catch (e) { fail(e); } })
          : [h('span', { class: 'sub' }, l.size ? mb(l.size) : !S.no_local && tr('Included', 'Có sẵn')), h('button', { class: 'k s g', style: 'height:36px;margin-bottom:4px;padding:0 14px;flex:none', disabled: !!tongues.loading, 'aria-label': (l.size ? tr('Download ', 'Tải ') : tr('Add ', 'Thêm ')) + tongue(l.code), onclick: () => add(l.code) }, l.size ? tr('Download', 'Tải') : tr('Add', 'Thêm'))]);
    const plain = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/gi, 'd').toLowerCase();
    const show = () => {
      const top = list.scrollTop, q = plain(page.q ?? ''), hit = tongues.all.filter(l => plain(tongue(l.code)).includes(q)), order = Object.keys(NAMES);
      const on = hit.filter(l => l.on), off = hit.filter(l => !l.on).sort((a, b) => tr(named(a.code).localeCompare(named(b.code), 'en'), order.indexOf(a.code) - order.indexOf(b.code)));
      const head = t => h('li', {}, h('h2', { class: 'h2', style: 'margin:14px 0 4px;font-size:17px' }, t));
      list.replaceChildren(...[on.length && head(tr('In use', 'Đang dùng')), ...on.map(row), on.length > 1 && !q && h('li', { class: 'sub', style: 'padding:10px 0 0' }, tr('BlitzFlow works out which of these you are speaking. The fewer there are, the more often it gets it right.', 'Khi bạn nói, app tự nhận ra là tiếng nào trong số này. Càng ít thứ tiếng thì nhận càng đúng.')),
        off.length && head(tr('Add a language', 'Thêm ngôn ngữ')), ...off.map(row), !hit.length && h('li', { class: 'sub', style: 'padding-top:16px;font-size:16px' }, tr('There is no such language.', 'Không có ngôn ngữ này.'))].filter(Boolean));
      list.scrollTop = top;
    };
    page.langs = show; show();
    return [bar(() => go(page.from ?? 'settings', page.from === 'welcome' && S.langs.length > 1 ? { step: 'try' } : {}), tr('Spoken languages', 'Ngôn ngữ nói')), h('div', { class: 'pg' },
      h('input', { class: 'in', type: 'search', id: 'find', style: 'height:46px;flex:none;margin-top:4px', placeholder: tr('Find a language', 'Tìm ngôn ngữ'), 'aria-label': tr('Find a language', 'Tìm ngôn ngữ'), value: page.q ?? '', oninput: e => { page.q = e.target.value; show(); } }), list)];
  },

  /** The introduction: at the first start, and again from Settings. */
  async welcome() {
    const all = STEPS.filter(s => !(page.again && s === 'lang') && !(mobile() && ['edge', 'says'].includes(s))), n = Math.max(0, all.indexOf(page.step)), step = all[n];
    const to = i => go('welcome', { again: page.again, step: all[i] }), end = async () => { if (page.again) return go('settings'); await set({ welcomed: true }); return land() ?? go('home'); }, last = n === all.length - 1, next = () => last ? end() : to(n + 1);
    const top = bar(n ? () => to(n - 1) : page.again && (() => go('settings')), tr('How to use it', 'Cách dùng'), h('span', { class: 'way', role: 'img', 'aria-label': tr(`Step ${n + 1} of ${all.length}`, `Bước ${n + 1} trên ${all.length}`) }, all.map((_, i) => h('i', { class: i === n ? 'mk1 hi' : 'mk1' }))));
    const more = h('button', { class: 'k', style: 'flex:none;height:58px;margin-top:auto;font-size:18px', onclick: next }, last ? tr('Start using it', 'Bắt đầu dùng') : tr('Next', 'Tiếp'));
    const key = () => h('kbd', { class: 'k s' }, combo('hold')), steps = list => h('ol', { class: 'how' }, list.map((t, i) => h('li', {}, h('span', { class: 'no' }, String(i + 1)), h('span', {}, t))));
    const guide = (...kids) => [top, h('div', { class: 'pg', style: 'gap:18px;padding:12px 20px 26px' }, kids, more)];

    if (step === 'lang') {
      tongues = await call('langs', { what: 'state', code: '' });
      const vi = tongues.all.find(l => l.code === 'vi'), box = h('div', { style: 'margin-top:auto;display:flex;flex-direction:column;gap:12px' });
      const show = ended => {
        if (ended && !tongues.error) return next();
        const busy = tongues.loading;
        box.replaceChildren(...busy ? [h('p', { role: 'status', style: 'font-size:18px;font-weight:600' }, tr(`Downloading ${tongue(busy)}, ${tongues.pct}%`, `Đang tải ${tongue(busy).toLowerCase()}, ${tongues.pct}%`)), h('progress', { class: 'wide', max: 100, value: tongues.pct, 'aria-label': tr('Downloading', 'Đang tải') })] : [
          ...tr([h('button', { class: 'k', style: 'height:62px', onclick: next }, 'English, included')], [
            h('button', { class: 'k', style: 'height:62px', onclick: () => S.langs.includes('vi') ? next() : add('vi') }, vi?.size ? `Tiếng Việt, tải ${Math.round(vi.size / 1e6)} MB` : 'Tiếng Việt'),
            h('button', { class: 'k g', style: 'height:62px', onclick: next }, 'Tiếng Anh, có sẵn')]),
          h('button', { class: tr('k g', 'link'), style: tr('height:62px', 'align-self:center;height:44px'), onclick: () => go('langs', { from: 'welcome' }) }, tr('Other languages', 'Ngôn ngữ khác'))]);
      };
      page.langs = show; show();
      return [top, h('div', { class: 'pg', style: 'padding-bottom:24px' }, h('h1', { class: 'lead', style: 'margin-top:12px' }, tr('What language\ndo you speak?', 'Bạn nói\ntiếng gì?')), h('p', { class: 'sel', style: 'margin-top:14px;font-size:18px;line-height:25px;text-wrap:balance' }, tr('Speech is recognized right on your device. You can add more languages later, in Settings.', 'Tải một lần, sau đó nhận dạng ngay trên máy. Thêm tiếng khác trong Cài đặt.')), h('button', { class: 'link', style: 'align-self:flex-start;gap:6px;margin-top:6px', onclick: () => set({ ui: tr('vi', 'en') }).then(again) }, icon('globe', 17), tr('Tiếng Việt', 'English')), box)];
    }

    if (step === 'try') {
      if (mobile() && !(B.perms?.mic && B.perms?.access)) return [top, h('div', { class: 'pg', style: 'padding-bottom:20px' }, h('h1', { class: 'lead m', style: 'margin-top:12px' }, tr('Two permissions and you’re set', 'Hai quyền là dùng được')), h('div', { style: 'margin-top:18px' }, perms()), h('span', { style: 'flex:1' }), h('button', { class: 'link', onclick: next }, tr('Later', 'Để sau')))];
      const ok = page.ok;
      return [top, h('div', { class: 'flood lit', style: 'clip-path:none;opacity:0;transition:opacity 200ms;pointer-events:none', id: 'glow' }),
        h('div', { class: 'pg', id: 'say', style: 'padding:12px 20px 16px;position:relative;z-index:6' }, h('h1', { class: 'lead', id: 'head' }, ok ? tr('Every word,\nloud and clear', 'Nghe rõ\ntừng chữ') : tr('Hold this key\nand speak', 'Giữ phím này,\nđọc thử')),
          h('p', { class: 'sel', style: 'margin-top:16px;font-size:23px;line-height:31px;font-weight:550;text-wrap:balance' }, ok || (tr(false, S.langs.includes('vi')) ? '“Hôm nay trời đẹp, mình đi cà phê nhé.”' : S.langs.length === 1 && S.langs[0] === 'en' ? '“It’s a lovely day, let’s get some coffee.”' : tr('Say any sentence you like.', 'Nói một câu bất kỳ.'))),
          h('div', { class: 'hole', id: 'talk', style: 'flex:none;height:238px;margin:auto 0' }, h('button', { class: 'big', ...(ok ? { onclick: next } : holdProps()) },
            h('span', { class: 'cap key' }, h('span', { style: 'display:flex;justify-content:space-between;align-items:flex-start' }, icon(ok ? 'check' : mobile() ? 'mic' : 'caps', 48), !ok && h('span', { class: 'led', style: 'margin-top:6px' })), h('span', { class: 'd' }, ok ? tr('Next', 'Tiếp') : mobile() ? tr('Hold to talk', 'Giữ để nói') : combo('hold'))))),
          h('button', { class: 'link', id: 'skip', style: `align-self:center;height:44px${ok ? ';visibility:hidden' : ''}`, onclick: next }, tr('Skip', 'Bỏ qua')))];
    }

    if (step === 'apps' && mobile()) return guide(h('h1', { class: 'lead m' }, tr('In other apps, look\nbeside the keyboard', 'Ở app khác, nút nằm\ncạnh bàn phím')),
      h('div', { class: 'desk', 'aria-hidden': 'true', style: 'height:300px' }, h('div', { class: 'scr' }, chat(h('div', { class: 'type' }, h('i', { class: 'caret' }))),
        h('div', { class: 'dock', style: 'position:absolute;right:14px;bottom:92px' }, h('span', { class: 'k g', style: 'width:48px;height:40px;padding:0' }, mark(20, '#F3F6EC'))),
        h('div', { style: 'position:absolute;inset:auto 0 0;padding:8px 8px 12px;background:#0B4A3D;display:flex;flex-direction:column;gap:7px' }, [10, 9, 7].map(k => h('div', { style: `display:flex;gap:5px;padding:0 ${(10 - k) * 9}px` }, Array.from({ length: k }, () => h('i', { class: 'mk1', style: 'flex:1;height:17px' }))))))),
      steps([tr('Tap a text box in any app. The green button appears.', 'Chạm vào ô gõ chữ ở app bất kỳ, nút xanh sẽ hiện ra.'), tr('Tap the button and talk.', 'Chạm nút rồi nói.'), tr('Tap it again, and your words are typed there.', 'Chạm lần nữa, chữ được gõ vào ô đó.')]));

    if (step === 'apps') return guide(h('h1', { class: 'lead m' }, tr('It types into\nany app', 'Gõ được vào\nmọi app')),
      chat(h('textarea', { class: 'type sel', id: 'field', rows: 3, spellcheck: 'false', 'aria-label': tr('Your message', 'Tin nhắn của bạn'), placeholder: tr(`Try it here: hold ${combo('hold')} and talk`, `Thử ở đây: giữ ${combo('hold')} rồi nói`) })),
      steps([tr('Click where you want to type.', 'Bấm vào chỗ cần gõ.'), tr(['Hold', key(), 'and talk.'], ['Giữ', key(), 'rồi nói.']), tr('Let go, and your words are typed there.', 'Thả ra, chữ được gõ vào đúng chỗ đó.')]),
      h('p', { class: 'tip' }, tr(['For a long text, press', key(), 'twice and talk without holding. Press once more to finish.'], ['Nói dài thì bấm', key(), 'hai lần để khỏi giữ, bấm lần nữa để xong.'])));

    if (step === 'edge') {
      const list = steps([tr('Move the pointer to the bottom edge. The button slides out.', 'Đưa chuột sát mép dưới, nút sẽ trượt ra.'), tr('Click it and talk. Click the red square to finish.', 'Bấm nút rồi nói. Bấm ô đỏ để xong.'), tr('Drag it to another edge if you like.', 'Muốn đổi chỗ thì kéo nút sang mép khác.')]);
      const did = i => { const li = list.children[i]; if (li.classList.contains('did')) return; li.classList.add('did'); li.firstChild.replaceChildren(icon('check', 22, 3)); };
      return guide(h('h1', { class: 'lead m' }, tr('Or use the button\nat the screen edge', 'Hoặc dùng nút\nở mép màn hình')), h('p', { style: 'margin-top:-6px;font-size:16px;line-height:22px;color:var(--fg2)' }, tr('Try it on this small screen. It doesn’t record anything.', 'Thử ngay trên màn hình nhỏ này, không ghi âm gì cả.')), desk(did), list);
    }

    const show = (s, over) => h('div', { class: 'dock', inert: true, 'aria-hidden': 'true', ...over }, face(s, {}, Date.now() - 7000)), on = show({ phase: 'listening' });
    wave(on, Array.from({ length: 18 }, (_, i) => Math.abs(Math.sin(i * 1.7))));
    return guide(h('h1', { class: 'lead m' }, tr('What the button\ntells you', 'Nút báo\ncho bạn biết gì')),
      h('div', { class: 'says' },
        on, h('p', {}, tr('The microphone is on.', 'Micro đang bật.'), B.os === 'windows' && tr(' Press Esc to cancel.', ' Bấm Esc để hủy.')),
        show({ phase: 'done', words: 9 }), h('p', {}, tr('Your words are typed. Undo takes them out.', 'Đã gõ xong. Hoàn tác để gỡ ra.')),
        show({ phase: 'loose', why: tr('There is no text box to paste into', 'Chưa có ô nào để dán'), text: tr('It’s a lovely day, let’s get some coffee.', 'Hôm nay trời đẹp, mình đi cà phê nhé.') }, { class: 'dock wide' }),
        h('p', { class: 'wide' }, tr('It found no text box, so your words wait here. Copy them, or click into a text box and press Paste here.', 'Không thấy ô gõ chữ nên chữ nằm chờ ở đây. Bạn sao chép, hoặc bấm vào một ô rồi bấm Dán vào đây.'))),
      h('p', { class: 'tip' }, tr('You can change the keys or hide the button in Settings.', 'Đổi phím hoặc ẩn nút trong Cài đặt.')));
  },
};

/** Somebody else's app, as the introduction draws it, with `field` to type into. */
const chat = field => h('div', { class: 'app' }, h('header', { 'aria-hidden': 'true' }, h('i'), h('i'), h('i')), h('p', { class: 'them' }, tr('Any plans for today?', 'Hôm nay làm gì không?')), field);
/** A small screen with the button on it, which behaves like the real one but does not listen. `did` hears about each thing tried. */
function desk(did) {
  const said = tr('Let’s get some coffee.', 'Mình đi cà phê nhé.'), bars = Array(18).fill(0), text = h('span');
  const hand = h('div', { class: 'hand' }, icon('point', 30, 1.6)), btn = h('div', { class: 'edge dock', 'data-at': 'bottom', style: 'left:50%' }), { paint } = painter(btn);
  const scr = h('div', { class: 'scr' }, chat(h('div', { class: 'type' }, text, h('i', { class: 'caret' }))), btn, hand);
  let phase = 'idle', near = false, began = 0, wait, tick, grab, moved = false;
  const out = () => btn.classList.toggle('out', near || phase !== 'idle' || btn.contains(document.activeElement));
  const show = (p, extra) => {
    clearTimeout(wait); clearInterval(tick); phase = p;
    paint(face({ phase, ...extra }, acts, began), false, btn.isConnected); out();
  };
  const acts = {
    talk: () => {
      if (moved) return;
      began = Date.now(); bars.fill(0); show('listening', { free: true });
      let n = 0;
      tick = setInterval(() => { n++; bars.push(Math.abs(Math.sin(n * .9) * Math.sin(n * .23))); bars.shift(); wave(btn, bars); btn.querySelector('.time').textContent = clock((Date.now() - began) / 1000); }, 90);
    },
    stop: () => { show('writing'); wait = setTimeout(() => { text.textContent = said; did(1); show('done', { words: said.split(' ').length }); wait = setTimeout(() => show('idle'), 4300); }, 700); },
    undo: () => { text.textContent = ''; show('idle'); },
  };
  const place = (x, y) => { const r = scr.getBoundingClientRect(); return [(x - r.left) / r.width, (y - r.top) / r.height, r]; };
  scr.addEventListener('pointermove', e => {
    const [x, y, r] = place(e.clientX, e.clientY);
    if (grab && !moved && Math.hypot(e.clientX - grab.x, e.clientY - grab.y) > 5) { moved = true; btn.classList.add('held'); scr.setPointerCapture(grab.id); }
    if (grab && moved) { btn.style.cssText = `left:${x * 100}%;top:${y * 100}%`; return; }
    const b = btn.getBoundingClientRect(), side = ['left', 'right'].includes(btn.dataset.at), away = { bottom: (1 - y) * r.height, top: y * r.height, left: x * r.width, right: (1 - x) * r.width }[btn.dataset.at];
    near = away < (near ? 56 : 26) && (side ? Math.abs(e.clientY - (b.top + b.bottom) / 2) : Math.abs(e.clientX - (b.left + b.right) / 2)) < 90;
    if (near) { hand.remove(); did(0); }
    out();
  });
  scr.addEventListener('pointerleave', () => { if (!grab) { near = false; out(); } });
  btn.addEventListener('focusin', out); btn.addEventListener('focusout', () => setTimeout(out));
  btn.addEventListener('pointerdown', e => { moved = false; if (e.button === 0 && e.target.closest('.grab')) grab = { x: e.clientX, y: e.clientY, id: e.pointerId }; });
  const drop = e => {
    if (grab && moved) {
      // to the nearest edge, as far along it as it was dropped
      const [x, y, r] = place(e.clientX, e.clientY), d = { left: x * r.width, right: (1 - x) * r.width, top: y * r.height, bottom: (1 - y) * r.height }, at = Object.keys(d).sort((a, b) => d[a] - d[b])[0], side = at === 'left' || at === 'right';
      btn.dataset.at = at; btn.classList.remove('held');
      btn.style.cssText = side ? `top:${Math.min(80, Math.max(20, y * 100))}%` : `left:${Math.min(70, Math.max(30, x * 100))}%`;
      did(2);
    }
    grab = null;
  };
  scr.addEventListener('pointerup', drop); scr.addEventListener('pointercancel', drop);
  show('idle');
  leave = () => { clearTimeout(wait); clearInterval(tick); };
  return h('div', { class: 'desk', style: 'height:262px' }, scr);
}

function pick(i, map, cur, f, label) {
  return opens(h('button', { class: 'pick' }, icon(i, 17), h('span', { class: 'one' }, map[cur]), icon('down', 15)), label, Object.entries(map), cur, f);
}
/** Android only: what has to be allowed before the button can appear beside the keyboard. */
function perms() {
  const p = B.perms ?? {}, row = (on, t, sub, what) => h('div', { class: 'row' }, h('span', { class: 't' }, t, h('span', { class: 'sub' }, sub)), on ? h('span', { style: 'color:#9AD9C2' }, icon('check', 26, 2.6)) : h('button', { class: 'k s', style: 'height:38px;margin-bottom:4px;padding:0 16px;flex:none', onclick: () => call('dock', { what, x: 0, y: 0 }) }, tr('Open', 'Mở')));
  return [row(p.mic, tr('Microphone', 'Micro'), tr('To hear you speak.', 'Để nghe bạn nói.'), 'mic'), row(p.access, tr('Accessibility', 'Trợ năng'), tr('To show the button beside the keyboard and type into text boxes. If it is blocked: open App info, tap the three dots, choose Allow restricted settings.', 'Để hiện nút khi bàn phím mở và viết chữ vào ô. Nếu bị chặn: mở Thông tin ứng dụng, bấm dấu ba chấm, chọn Cho phép cài đặt bị hạn chế.'), 'access')];
}

const SAMPLE = () => tr(['so um let’s meet at 2 no wait 3 tomorrow and uh remember to bring the report file', 'So let’s meet at 3 tomorrow, and remember to bring the report file.', 'Let’s meet at 3 tomorrow. Remember to bring the report.', 'Meet at 3 tomorrow,\nbring the report.'], ['ờ thì mai mình họp lúc 2 giờ à không 3 giờ nhé ừm nhớ mang cái file báo cáo', 'Thì mai mình họp lúc 3 giờ nhé, nhớ mang cái file báo cáo.', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.', 'Mai họp 3 giờ,\nmang báo cáo.']);
const TONES = () => tr({ casual: ['Casual', 'let’s meet at 3 tmrw, bring the report'], normal: ['Normal', 'Let’s meet at 3 tomorrow. Remember to bring the report.'], formal: ['Polite', 'We will meet at 3 tomorrow. Please bring the report with you.'], raw: ['Word for word', 'let’s meet at 3 tomorrow remember to bring the report file'] }, { casual: ['Thân mật', 'mai họp 3h nha, nhớ mang báo cáo'], normal: ['Bình thường', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.'], formal: ['Lịch sự', 'Ngày mai chúng ta họp lúc 3 giờ, anh chị vui lòng mang theo báo cáo.'], raw: ['Nguyên văn', 'mai mình họp lúc 3 giờ nhé nhớ mang cái file báo cáo'] });

// ---- AI ----

const ROUTER = 'https://openrouter.ai/api/v1';
const APIS = [[ROUTER, 'OpenRouter'], ['https://api.openai.com/v1', 'OpenAI'], ['https://api.anthropic.com/v1', 'Anthropic'], ['https://generativelanguage.googleapis.com/v1beta/openai', 'Google Gemini'], ['https://api.groq.com/openai/v1', 'Groq'], ['https://api.deepseek.com/v1', 'DeepSeek']];
const apiName = () => APIS.find(([u]) => u === S.api)?.[1] ?? new URL(S.api).host;
/** Only addresses on this computer or the home network come without encryption, and those want no key. */
const hasKey = (api = S.api) => B.keys.includes(api) || api.startsWith('http:');
/** Who the words are sent to. */
const source = () => ({ claude: 'Claude', codex: 'Codex' })[S.ai_from] ?? apiName();
const plans = {};
/** Whether a plan can be used here; asked once, for it means starting the program. */
const plan = who => plans[who] ??= call('ai_plan', { who }).catch(e => { delete plans[who]; throw e; });
/** Never leaves the AI on when it cannot work. */
async function offUnless(ok) {
  if (!S.ai || ok) return;
  await set({ ai: false }); again();
  toast(tr(`AI is off until ${source()} is set up.`, `AI tạm tắt tới khi cài xong ${source()}.`));
}
const seconds = () => ({ claude: 8, codex: 10 })[S.ai_from] ?? 4;

/** Turns the AI on, or shows what is missing. */
async function turnOn() {
  const patch = { ai: true, level: Math.max(2, S.level) };
  const missing = async (text, id) => { if (page.name !== 'ai') { page = { name: 'ai', back: page }; await draw(); } document.getElementById(id)?.focus(); toast(text); return false; };
  if (S.ai_from !== 'api') { try { await plan(S.ai_from); } catch (e) { return missing(String(e)); } return set(patch); }
  if (!hasKey()) return missing(mobile() ? tr('Add an API key first.', 'Thêm khóa API trước đã.') : tr('Add an API key first, or choose Claude or Codex.', 'Thêm khóa API trước đã, hoặc chọn Claude hay Codex.'), 'key');
  if (!S.model) {
    if (S.api !== ROUTER) return missing(tr('Choose a model first.', 'Chọn model trước đã.'), 'model');
    try { models ??= await call('ai_models'); } catch (e) { fail(e); return false; }
    const m = order(models, 'value')[0];
    Object.assign(patch, { model: m.id, think_off: m.think_off });
  }
  return set(patch);
}
/** Sends speech to OpenRouter from now on, with the suggested model if none was chosen yet. */
async function cloudOn() {
  const patch = { cloud: true };
  if (!S.stt.model) {
    try { voices ??= await call('speech_models'); } catch (e) { fail(e); return false; }
    const m = voices.find(m => m.best) ?? voices[0];
    patch.stt = { model: m.id, terms: m.terms, times: m.times };
  }
  return set(patch);
}
/** Where the key of the service at `api` goes in; `done` runs once it is saved. */
function keyBox(api, name, done) {
  const label = tr(`${name} key`, `Khóa ${name}`);
  const key = h('input', { class: 'in', id: 'key', type: 'password', autocomplete: 'off', placeholder: B.keys.includes(api) ? tr('Key saved. Paste a new one to replace it', 'Đã lưu khóa. Dán khóa mới để đổi') : label + (hasKey(api) ? tr(', if it wants one', ', nếu cần') : ''), 'aria-label': label, style: 'height:46px', onchange: async () => {
    if (!key.value.trim()) return;
    try { B.keys = await run('ai_key', { key: key.value, api }); } catch { return; }
    key.value = ''; if (api === S.api) models = null;
    toast(tr('The key is saved on this device.', 'Đã lưu khóa trên máy này.')); done();
  } });
  return key;
}
const modelName = m => h('span', { class: 'one', style: 'display:block;font-size:16px;line-height:21px;font-weight:600' }, m.name || m.id);
/** A list of models to choose from. `now` is the id in use, `take` hears about a new choice. `sorts`, `order` and `head` are for lists
 *  that say more than names; `find` is for services that may have more models than they list, so any id can be typed. */
function chooser(kind, { load, now, take, sorts, order = l => l, cells, head, find }) {
  let all, note = '';
  const using = h('button', { class: 'using', onclick: () => list.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'center', behavior: 'smooth' }) }), list = h('div', { role: 'group', 'aria-label': 'Model', class: 'mlist', style: find ? 'margin-top:12px' : null }), tabs = h('div', {});
  const field = find && h('input', { class: 'in', id: 'model', type: 'search', autocomplete: 'off', spellcheck: 'false', placeholder: tr('Find or type a model', 'Tìm hoặc gõ tên model'), 'aria-label': tr('Find or type a model', 'Tìm hoặc gõ tên model'), style: 'height:46px', oninput: () => draws() });
  function draws() {
    const id = now(), q = field ? field.value.trim() : '', hit = order(all ?? [], sorted[kind]).filter(m => `${m.id} ${m.name}`.toLowerCase().includes(q.toLowerCase()));
    if (find && id && !q && !hit.some(m => m.id === id)) hit.unshift({ id, name: id });
    if (q && !hit.some(m => m.id === q)) hit.push({ id: q, name: tr(`Use “${q}”`, `Dùng “${q}”`) });
    list.replaceChildren(...[!all && h('p', { class: 'sub', style: 'padding:14px 0 6px' }, note || tr('Getting the list of models…', 'Đang lấy danh sách model…')), note && h('button', { class: 'k g s2', style: 'height:42px;margin-bottom:10px', onclick: fill }, tr('Load again', 'Tải lại')),
      ...hit.map(m => h('button', { class: 'mrow', 'aria-pressed': String(m.id === id), onclick: async () => { await take(m); draws(); } }, cells(m, m.id === id), m.id === id && icon('check', 22, 3)))].filter(Boolean));
    using.replaceChildren(h('span', { class: 'one', style: 'display:block' }, id ? [tr('In use: ', 'Đang dùng '), h('b', {}, all?.find(m => m.id === id)?.name || id)] : tr('No model chosen.', 'Chưa chọn model.')));
  }
  const fill = async () => { note = ''; draws(); try { all = await load(); } catch (e) { note = String(e?.message ?? e); } draws(); };
  const drawTabs = () => { tabs.replaceChildren(segs(sorts, sorted[kind], v => { sorted[kind] = v; drawTabs(); draws(); })); glide(tabs); };
  if (sorts) drawTabs();
  fill();
  return [h('h2', { class: 'h2', style: 'margin:22px 0 0' }, 'Model'), using, sorts && tabs, field, head && h('div', { class: 'sub', style: 'display:flex;justify-content:space-between;margin:14px 0 6px' }, head.map(t => h('span', {}, t))), list];
}
const order = (l, by) => [...l].sort((a, b) => by === 'cheap' ? a.per_1000 - b.per_1000 : by === 'smart' ? (b.score ?? -1) - (a.score ?? -1) : b.value - a.value);
/** Real sums are often far below a cent. */
const money = n => !n ? '$0' : n < 0.00001 ? dec('<$0.00001') : dec('$' + (n < 0.01 ? n.toFixed(5) : n < 1 ? n.toFixed(3) : n.toFixed(2)).replace(/(\.\d\d\d*?)0+$/, '$1'));
let asked = null, askedAt = 0;
/** OpenRouter's own figures, asked for at most once a minute. */
function account(now) {
  if (!asked || Date.now() - askedAt > (now ? 5e3 : 6e4)) { askedAt = Date.now(); asked = call('ai_account'); asked.catch(() => { asked = null; }); }
  return asked;
}
function costRow() {
  const sum = h('span', { class: 'sub' });
  quiet(account().catch(() => call('ai_bill')).then(a => { sum.textContent = `${money(a.month)} ${tr('this month', 'tháng này')}`; }));
  return h('button', { class: 'row go', onclick: () => go('cost', { back: page }) }, h('span', { class: 't' }, tr('AI cost', 'Chi phí AI')), sum, icon('next', 18));
}
/** Asks the AI for one sentence and shows it, with the time it took. */
const tryButton = () => {
  const b = h('button', { class: 'k g s2', style: 'height:42px', onclick: async () => {
    b.disabled = true; b.replaceChildren(tr('Trying', 'Đang thử')); const t = Date.now();
    try { toast(`${await call('ai_try', { text: tr('Um, so let’s meet at 3 tomorrow, and uh, remember to bring the report file.', 'Ờ thì mai mình họp lúc 3 giờ nhé, nhớ mang cái file báo cáo.') })} (${dec(((Date.now() - t) / 1000).toFixed(1))} ${tr('sec', 'giây')})`, null, null, 9000); } catch (e) { fail(e); }
    b.disabled = false; b.replaceChildren(tr('Try the AI', 'Thử AI'));
  } }, tr('Try the AI', 'Thử AI'));
  return b;
};

/** The user's own Claude Code or Codex, already signed in on this computer. */
function planPart(who) {
  const claude = who === 'claude', app = claude ? 'Claude Code' : 'Codex', box = h('div', { role: 'status' });
  const look = async () => {
    box.replaceChildren(h('p', { class: 'sub', style: 'padding:14px 0' }, tr(`Looking for ${app} on this computer…`, `Đang tìm ${app} trên máy này…`)));
    try {
      const p = await plan(who), list = p.models.some(([id]) => id === p.now) ? p.models : [[p.now, p.now], ...p.models];
      box.replaceChildren(h('div', { class: 'row', style: 'border-top:0' }, h('span', { style: 'color:#9AD9C2' }, icon('check', 24, 2.6)), h('span', { class: 't' }, tr(`${app} is ready to use.`, `${app} đã sẵn sàng.`))),
        choose('Model', list, p.now, v => { p.now = v; set({ [who]: v }); }), S.ai && h('div', { style: 'border-top:1px solid var(--ln);padding:14px 0 18px' }, tryButton()));
    } catch (e) {
      box.replaceChildren(h('p', { class: 'msg', style: 'margin:4px 0 14px' }, String(e?.message ?? e)), h('button', { class: 'k g s2', style: 'height:42px;margin-bottom:18px', onclick: look }, tr('Look again', 'Tìm lại')));
    }
  };
  look();
  return h('div', { style: 'margin-top:14px' }, box, h('p', { class: 'sub', style: 'border-top:1px solid var(--ln);padding-top:12px' }, claude ? tr('BlitzFlow runs the Claude Code you installed and signed in to. It never sees your sign-in. Every use counts toward your plan’s limits.', 'BlitzFlow chạy Claude Code bạn đã cài và đăng nhập, không đụng tới thông tin đăng nhập. Mỗi lần dùng tính vào hạn mức của gói.')
    : tr('BlitzFlow runs the Codex you installed and signed in to with ChatGPT. It never sees your sign-in. Every use counts toward your plan’s limits.', 'BlitzFlow chạy Codex bạn đã cài và đăng nhập bằng ChatGPT, không đụng tới thông tin đăng nhập. Mỗi lần dùng tính vào hạn mức của gói.')));
}

/** OpenRouter or any other service that answers in the same way, with the user's own key. */
function apiPart() {
  // `blank`: another address is wanted and not there yet, and a key typed now would go to the wrong one
  const api = S.api, known = APIS.some(([u]) => u === api), blank = known && page.other, mine = !known || blank, open = api === ROUTER && !blank, has = hasKey(), saved = B.keys.includes(api);
  const use = async to => { if (!await set({ api: to })) return; models = null; page.other = false; again(); offUnless(hasKey() && S.model); };
  const where = h('input', { class: 'in', id: 'api', type: 'url', autocomplete: 'off', spellcheck: 'false', placeholder: 'https://api.example.com/v1', 'aria-label': tr('Address of the service', 'Địa chỉ dịch vụ'), style: 'height:46px;margin-top:10px', value: known ? '' : api, onchange: () => { if (where.value.trim()) use(where.value); } });
  const forget = async () => {
    const spoken = S.cloud && api === ROUTER;
    try { B.keys = await run('ai_key', { key: '', api }); } catch { return; }
    if (spoken) toast(S.no_local ? tr('Speech needs that key, so TinyASR is being downloaded again.', 'Nhận dạng cần khóa đó, nên TinyASR đang được tải lại.') : tr('Speech is recognized on this device again.', 'Tiếng nói lại được nhận dạng trên máy.'));
    if (S.ai && !hasKey()) await set({ ai: false });
    models = null; again();
  };
  const list = () => chooser('ai', {
    // the address can change while the list is on its way
    load: async () => { const l = models ?? await call('ai_models'); if (api === S.api) models = l; return l; },
    now: () => S.model, take: m => set({ model: m.id, think_off: !!m.think_off }), find: !open,
    cells: (m, on) => [open && h('span', { class: 'v', title: tr('Intelligence score', 'Điểm thông minh') }, m.score == null ? '–' : String(Math.round(m.score))),
      h('span', { class: 'n' }, modelName(m), (open || on) && h('span', { class: 'sub' }, on ? h('b', {}, tr('In use', 'Đang dùng')) : m.id.split('/')[0], m.slow && tr(' · often over 4 seconds', ' · hay quá 4 giây'))),
      open && h('span', { class: 'usd' }, m.per_1000 ? usd(m.per_1000) : tr('Free', 'Miễn phí'))],
    ...open && { order, sorts: [['value', tr('Best value', 'Đáng tiền')], ['cheap', tr('Cheapest', 'Rẻ nhất')], ['smart', tr('Smartest', 'Giỏi nhất')]], head: [tr('Intelligence score', 'Điểm thông minh'), tr('Price per 1,000 texts', 'Giá 1.000 câu')] },
  });
  return h('div', { style: 'margin-top:10px' },
    choose(tr('Service', 'Dịch vụ'), [...APIS, ['', tr('Other address…', 'Địa chỉ khác…')]], mine ? '' : api, v => { if (v) return use(v); page.other = true; again().then(() => document.getElementById('api')?.focus()); }),
    mine && [h('p', { class: 'sub' }, tr('Any service that works like OpenAI’s, also one on your own computer such as Ollama or LM Studio.', 'Dịch vụ nào dùng cùng kiểu với OpenAI đều được, kể cả chạy trên máy bạn như Ollama hay LM Studio.')), where],
    !blank && h('div', { style: 'margin-top:10px' }, keyBox(api, mine ? 'API' : apiName(), again)),
    has && !blank && h('div', { style: 'display:flex;gap:8px;margin:14px 0 18px' }, S.ai && tryButton(), saved && h('button', { class: 'flat', style: `height:42px;padding:0 10px;color:var(--fg2)${S.ai ? '' : ';margin-left:-10px'}`, onclick: forget }, tr('Remove key', 'Xóa khóa'))),
    open && has && costRow(),
    !blank && (open || has ? list() : h('p', { class: 'sub', style: 'margin-top:14px' }, tr('Add the key to see the models.', 'Thêm khóa để xem các model.'))));
}
const usd = n => dec('$' + (n < 0.1 ? n.toFixed(3) : n.toFixed(2)));

const writeTabs = {
  async tidy() {
    const lv = S.ai ? S.level : Math.min(S.level, 1), F = [[20, 27, 450, 84], [23, 30, 560, 94], [28, 35, 700, 104], [33, 40, 860, 106]][lv];
    const pickLv = async n => {
      if (n >= 2 && !S.ai) { again(); return toast(tr('This level needs AI, so your text is sent to the AI you choose.', 'Mức này cần AI, chữ sẽ được gửi tới AI bạn chọn.'), tr('Turn on AI', 'Bật AI'), async () => { if (await turnOn()) { await set({ level: n }); again(); } }, 8000); }
      await set({ level: n }); again();
    };
    const rule = (k, t) => toggle(t, S.rules[k], v => set({ rules: { ...S.rules, [k]: v } }));
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' },
      h('div', { class: 'plate', style: 'height:160px;box-sizing:border-box;padding:16px 20px 12px;display:flex;flex-direction:column;justify-content:space-between' }, h('p', { class: 'd', 'aria-live': 'polite', style: `letter-spacing:-.02em;font-size:${F[0]}px;line-height:${F[1]}px;font-weight:${F[2]};font-stretch:${F[3]}%;white-space:pre-line;text-wrap:pretty` }, SAMPLE()[lv]), h('p', { style: 'font-size:14px;line-height:18px;color:#46605A' }, [tr('Keeps every word exactly as you said it.', 'Giữ đúng từng chữ bạn nói.'), tr('Drops fillers, adds punctuation. Runs on your device.', 'Bỏ từ đệm, thêm dấu câu. Chạy trên máy.'), tr('AI drops what isn’t needed and keeps your way of talking.', 'AI bỏ chữ thừa, giữ cách nói của bạn.'), tr('AI rewrites it as short as it can be.', 'AI viết lại ngắn nhất có thể.')][lv])),
      h('label', { class: 'rec', style: 'display:block;margin-top:20px;height:58px;border-radius:18px;box-sizing:border-box;padding:5px 8px 9px' }, h('span', { class: 'vh' }, tr('How much to clean up', 'Mức làm gọn')), h('input', { type: 'range', class: 'fd', min: 0, max: 3, step: 1, value: lv, onchange: e => pickLv(+e.target.value) })),
      h('div', { style: 'display:flex;justify-content:space-between;padding:0 8px' }, [tr('Off', 'Không'), tr('Light', 'Nhẹ'), tr('Medium', 'Vừa'), tr('Strong', 'Mạnh')].map((t, i) => h('button', { style: `width:62px;height:38px;padding:0;border:0;background:none;font:inherit;font-size:15px;cursor:pointer;color:${i === lv ? '#F3F6EC' : '#A8CDBE'};font-weight:${i === lv ? 750 : 500}`, 'aria-pressed': String(i === lv), onclick: () => pickLv(i) }, t))),
      rule('fix_self', tr('Follow when you correct yourself', 'Hiểu khi bạn tự sửa lời')), rule('fillers', tr('Leave out fillers: um, uh, erm', 'Bỏ từ đệm: ờ, ừm, kiểu như')), rule('lists', tr('Put lists on separate lines', 'Tự xuống dòng khi liệt kê')))];
  },
  async tone() {
    const { items } = await call('history', { q: '', skip: 0, n: 200 }), apps = [...new Set([...Object.keys(S.tones).filter(a => a !== '*'), ...items.map(i => i.app).filter(a => a && a !== 'BlitzFlow')])].slice(0, 20);
    const one = (a, name) => { const t = S.tones[a] ?? S.tones['*'] ?? 'normal'; return h('div', { style: 'border-top:1px solid var(--ln);padding:8px 0 12px' }, h('div', { style: 'display:flex;align-items:center;justify-content:space-between;gap:10px;height:46px' }, h('span', { class: 'h one', style: 'font-size:20px' }, name), choose(tr('Tone in ', 'Giọng ở ') + name, Object.entries(TONES()).map(([k, v]) => [k, v[0]]), t, async v => { await set({ tones: { ...S.tones, [a]: v } }); again(); }, true)), h('p', { class: 'sub', style: 'font-size:15px;line-height:20px;margin-top:3px' }, TONES()[t][1])); };
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' }, !S.ai && h('p', { class: 'sub', style: 'margin-bottom:12px' }, tr('AI is off: Casual only drops the final full stop, and Polite is the same as Normal.', 'Chưa bật AI: Thân mật chỉ bỏ dấu chấm cuối, Lịch sự giống Bình thường.')), one('*', apps.length ? tr('Other apps', 'App khác') : tr('Every app', 'Mọi app')), apps.map(a => one(a, a)))];
  },
  async tpl() {
    if (page.edit != null) {
      const t = S.templates[page.edit] ?? { name: '', what: '' }, a = h('input', { class: 'in', value: t.name, placeholder: tr('Translate to Japanese', 'Dịch sang tiếng Nhật'), style: 'height:48px' }), b = h('textarea', { class: 'in sel', value: t.what, placeholder: tr('Tell the AI what to do with the text', 'Nói rõ AI cần làm gì với đoạn chữ'), style: 'height:130px;padding:12px 14px;resize:none;line-height:22px' }), keep = async l => { if (await set({ templates: l })) go('write', { tab: 'tpl' }); };
      return [h('div', { class: 'pg grow', style: 'display:flex;gap:12px;padding-top:14px;padding-bottom:8px' }, a, b, h('button', { class: 'k', style: 'height:48px;flex:none;margin-bottom:4px', onclick: () => { const n = { name: a.value.trim(), what: b.value.trim() }; if (!n.name) return a.focus(); if (!n.what) return b.focus(); const l = [...S.templates]; l.splice(page.edit, page.edit < l.length ? 1 : 0, n); keep(l); } }, tr('Save template', 'Lưu mẫu')),
        h('div', { style: 'display:flex;gap:10px' }, h('button', { class: 'k g', style: 'height:44px;flex:1', onclick: () => go('write', { tab: 'tpl' }) }, tr('Cancel', 'Thôi')), S.templates[page.edit] && sure(h('button', { class: 'k g', style: 'height:44px;flex:1' }, icon('trash'), tr('Delete', 'Xóa')), () => keep(S.templates.filter((_, j) => j !== page.edit)))))];
    }
    const works = B.os === 'windows';
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' }, h('p', { style: 'margin-bottom:12px;font-size:16px;line-height:22px;text-wrap:pretty' }, works ? tr('Select text in any app, then press the two keys.', 'Bôi đen chữ ở app bất kỳ rồi bấm hai phím.') : tr('Shortcuts for templates only work on Windows for now.', 'Phím tắt cho mẫu hiện mới có trên Windows.')), !S.ai && h('div', { style: 'display:flex;align-items:center;gap:14px;margin-bottom:14px' }, h('p', { class: 'sub', style: 'flex:1' }, tr('Templates use AI, which is off.', 'Mẫu cần AI, hiện đang tắt.')), h('button', { class: 'k s g', style: 'height:38px;margin-bottom:4px;padding:0 14px;font-size:15px;flex:none', onclick: () => go('ai', { back: page }) }, tr('Set up AI', 'Cài AI'))),
      h('ul', {}, S.templates.map((t, n) => h('li', { style: 'border-top:1px solid var(--ln)' }, h('button', { style: 'width:100%;display:flex;align-items:center;gap:14px;padding:12px 0;border:0;background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onclick: () => go('write', { tab: 'tpl', edit: n }) }, works && n < 9 && h('span', { style: 'flex:none;display:flex;gap:6px' }, h('kbd', { class: 'k s', style: 'width:48px;height:44px;margin-bottom:4px;font-size:14px' }, 'Alt'), h('kbd', { class: 'k s d', style: 'width:42px;height:44px;margin-bottom:4px;font-size:21px;font-weight:800' }, String(n + 1))), h('span', { style: 'min-width:0' }, h('strong', { class: 'one', style: 'display:block;font-size:17px;line-height:22px;font-weight:650' }, t.name), h('span', { class: 'cl sub', style: 'margin-top:2px;font-size:14px;line-height:19px' }, t.what))))))),
      h('div', { style: 'flex:none;padding:8px 20px 6px' }, h('button', { class: 'k g', style: 'width:100%;height:46px', onclick: () => go('write', { tab: 'tpl', edit: S.templates.length }) }, icon('plus'), tr('Add a template', 'Thêm mẫu')))];
  },
};

// ---- drawing ----

const DEEP = { history: 1, stats: 1, settings: 1, item: 2, meet: 2, langs: 2, speech: 2, ai: 2, cost: 3 }, STEPS = ['lang', 'try', 'apps', 'edge', 'says'];
const place = p => (p.again ? 2 : DEEP[p.name] ?? 0) + (p.edit != null ? 1 : 0) + Math.max(0, STEPS.indexOf(p.step)) / 9;
let leave = null, turn = 0, shown = { name: '' };
async function draw(same) {
  const t = ++turn, focus = document.activeElement?.id, sel = same && focus && [document.activeElement.selectionStart, document.activeElement.selectionEnd];
  const old = leave; leave = null;
  let kids;
  try { kids = await pages[page.name](); } catch (e) { kids = [bar(() => go('home'), tr('Something went wrong', 'Có lỗi')), h('p', { class: 'pg sel' }, String(e?.message ?? e))]; }
  if (t !== turn) { leave?.(); leave = old; return; }
  old?.();
  const top = same ? root.querySelector('.grow')?.scrollTop : 0, rows = same && page.name === 'home' ? [...root.querySelectorAll('.it')].map(e => e.dataset.id) : [];
  kids = kids.flat(3).filter(Boolean);
  // what stays is never taken out: a message, a closing menu, the keys at the bottom
  for (const c of [...root.children]) if (!kids.includes(c) && c !== toastEl && c !== over && !(c.matches('.veil') && (same || c.inert))) c.remove();
  let next = root.firstChild;
  for (const k of kids) if (k === next) next = next.nextSibling; else root.insertBefore(k, next);
  if (top) { const g = root.querySelector('.grow'); if (g) g.scrollTop = top; }
  if (same && focus) { const e = document.getElementById(focus); e?.focus(); try { if (sel) e.setSelectionRange(...sel); } catch { /* not a text field */ } }
  light(); press();
  arrive(kids, same, rows);
  root.dataset.page = page.name; shown = page;
  if (page.step === 'apps') document.getElementById('field')?.focus();
}
/** The new page comes from the side it lies on; what is the same on both stands still. */
function arrive(kids, same, rows) {
  const tab = page.name === shown.name, order = TABS().map(([n]) => n), slid = glide(root, tab || same);
  if (rows.length) {
    // a new text pushes the others down
    const all = [...root.querySelectorAll('.it')], n = all.findIndex(e => e.dataset.id === rows[0]);
    if (n > 0) { const by = all[n].offsetTop - all[0].offsetTop; all.slice(0, 12).forEach((e, i) => move(e, [{ transform: `translateY(${-by}px)`, opacity: i < n ? 0 : 1 }, { transform: 'none', opacity: 1 }], 340)); }
  }
  if (same || !shown.name) return;
  const way = Math.sign(place(page) - place(shown)) || (tab ? slid : Math.sign(order.indexOf(page.name) - order.indexOf(shown.name)));
  for (const k of kids) {
    if (k.matches('.nav,.flood,.pair,#glow,.toast,.drop')) continue;
    if (k.matches('.bar')) { if (!tab) move(k.firstChild, [{ opacity: 0 }, { opacity: 1 }], 200, 'ease-out'); continue; }
    if (tab && k.querySelector('.tabs') && !k.matches('.pg')) continue;
    move(k, [{ opacity: 0, transform: `translateX(${way * 26}px)` }, { opacity: 1, transform: 'none' }], 260);
  }
}
/** Redraws for news from the app, but not under somebody's typing. */
let later;
function news() {
  clearTimeout(later);
  later = setTimeout(() => { if (['home', 'history'].includes(page.name) && talk.phase !== 'listening' && !pressed) again(); }, 60);
}

on('state', v => {
  if (v.phase === 'listening' && talk.phase !== 'listening') { began = Date.now(); words = []; }
  talk = v;
  light();
  const glow = document.getElementById('glow');
  if (glow) { glow.style.opacity = +(v.phase === 'listening'); document.getElementById('say').classList.toggle('lit-text', v.phase === 'listening'); }
  if (page.name === 'welcome') {
    if (document.getElementById('glow') && (v.phase === 'done' || v.phase === 'loose')) { page.ok = v.text; draw(); }
    if (v.phase === 'error') toast(v.text, v.mic && !mobile() ? tr('Change mic', 'Đổi micro') : null, () => go('settings'));
    return;
  }
  if (v.phase === 'error') toast(v.text, v.mic && !mobile() ? tr('Change mic', 'Đổi micro') : null, () => go('settings'));
  if (v.note) toast(v.local ? tr(`Recognized on this device. ${v.note}`, `Đã nhận dạng trên máy. ${v.note}`) : tr(`Pasted without AI. ${v.note}`, `Dán bản chưa qua AI. ${v.note}`));
  if (v.phase === 'idle' || v.phase === 'done' || v.phase === 'loose') news();
});
on('live', v => { words = v; if (talk.phase === 'listening') light(); });
on('history', news);
on('meeting', id => { if (page.name === 'meet' && page.id === id || page.name === 'notes' && page.tab === 'meets') again(); });
on('perms', p => { B.perms = p; if (['welcome', 'settings'].includes(page.name)) again(); });
// words spoken into this window go where its cursor is
on('insert', text => {
  const e = document.activeElement;
  if (!e?.matches('textarea,input:not([type=checkbox]):not([type=range])')) return;
  const [a, b] = [e.selectionStart ?? e.value.length, e.selectionEnd ?? e.value.length], gap = a > 0 && !/\s$/.test(e.value.slice(0, a)) ? ' ' : '';
  e.setRangeText(gap + text, a, b, 'end');
  e.dispatchEvent(new Event('input', { bubbles: true }));
});
const watch = () => call('watch', { on: !document.hidden }).catch(() => {});
document.addEventListener('visibilitychange', watch);
window.addEventListener('contextmenu', e => { if (!e.target.closest('.sel,.in')) e.preventDefault(); });
window.addEventListener('blur', letGo);

// the page is drawn for 420 x 720; when Windows enlarges it the window has to grow with it, and on a low screen it has to shrink
let fits = 0;
const right = () => mobile() || Math.abs(innerWidth - 420) < 2 && Math.abs(innerHeight - 720) < 2 && innerHeight <= screen.availHeight;
const fit = async () => {
  if (right()) { fits = 0; return; }
  if (++fits < 5) await call('window', { what: 'fit', dpr: devicePixelRatio }).catch(() => {});
};
/** Nobody has seen the window so far. It opens in its own size, with everything in it. A hidden page gets no timers and no
    resize event, so it only waits for the window. */
async function open() {
  if (mobile()) return;
  await fit();
  await call('window', { what: 'ready' }).catch(() => {});
}

try {
  // whatever happened before this comes with the answer, whatever happens after it is heard
  await Promise.all(ears);
  B = await call('boot'); S = B.settings; speak(S.ui);
  window.addEventListener('resize', fit);
  up = await call('update', { what: 'state' }).catch(() => up);
  if (!S.welcomed) page = { name: 'welcome' };
  const early = k => (B.early ?? []).filter(e => e[0] === k).map(e => e[1]);
  await (brought(early('brought').flat()) ?? draw());
  early('oops').slice(-1).forEach(fail);
  if (B.missing.length) toast(tr(`Speech files are missing: ${B.missing.join(', ')}. Reinstall BlitzFlow.`, `Thiếu file nhận dạng: ${B.missing.join(', ')}. Cài lại BlitzFlow.`), null, null, 60000);
  watch();
} catch (e) { root.replaceChildren(h('p', { class: 'pg', style: 'padding-top:60px' }, tr(`BlitzFlow could not open: ${e?.message ?? e}`, `Không mở được BlitzFlow: ${e?.message ?? e}`))); }
await open();
