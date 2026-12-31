import { call, on, h, icon, mark, clock, num } from './lib.js';

const root = document.getElementById('app');
let B, S;                       // what the app told us at start; its settings
let page = { name: 'home' };
let talk = { phase: 'idle' }, began = 0, words = [], pressed = false;
let models = null, sort = 'value';
const mobile = () => B.os === 'android';
const uid = () => Date.now();

// ---- small pieces ----

let toastEl, toastT, toastEnd = 0;
function toast(text, label, act, ms = 5000) {
  toastEl?.remove(); clearTimeout(toastT);
  toastEl = h('div', { class: 'toast', role: 'status' }, h('span', {}, text), label && h('button', { class: 'k g', onclick: () => { toastEnd = 0; toastEl.remove(); act(); } }, label));
  root.append(toastEl);
  toastEnd = Date.now() + ms;
  toastT = setTimeout(() => toastEl.remove(), ms);
}
const fail = e => toast(String(e?.message ?? e));
/** Runs a command and says so when it does not work. */
const run = (name, args) => call(name, args).catch(e => { fail(e); throw e; });
const quiet = p => p.catch(() => {});

async function set(patch) {
  try { S = B.settings = await call('set', { patch }); return true; } catch (e) { fail(e); return false; }
}
const go = (name, arg = {}) => { page = { name, ...arg }; draw(); };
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
  return { days, time: `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`, day: days === 0 ? 'Hôm nay' : days === 1 ? 'Hôm qua' : `${d.getDate()}/${d.getMonth() + 1}` };
}
const long = s => s >= 3600 ? `${Math.floor(s / 3600)} giờ ${Math.round(s % 3600 / 60)} phút` : s >= 60 ? `${Math.round(s / 60)} phút` : `${Math.round(s)} giây`;

function bar(back, title, right) {
  return h('header', { class: 'bar', 'data-tauri-drag-region': true, style: back ? 'padding-left:16px' : null },
    back ? h('button', { class: 'back', onclick: back, 'aria-label': 'Quay lại, ' + title }, icon('back', 22), h('span', {}, title))
      : h('div', { class: 'brand', 'data-tauri-drag-region': true }, mark(), 'BlitzFlow'),
    right,
    !back && h('button', { class: 'ib', id: 'gear', 'aria-label': fresh() ? 'Cài đặt, có bản mới' : 'Cài đặt', onclick: () => go('settings') }, icon('set')),
    !mobile() && h('button', { class: 'ib', 'aria-label': 'Thu nhỏ', onclick: () => call('window', { what: 'min' }) }, icon('min')),
    !mobile() && h('button', { class: 'ib', 'aria-label': 'Đóng cửa sổ', onclick: () => call('window', { what: 'close' }) }, icon('close')));
}
const TABS = [['home', 'mic', 'Nói'], ['notes', 'note', 'Ghi chú'], ['words', 'word', 'Từ'], ['write', 'write', 'Viết lại']];
const nav = () => h('nav', { class: 'nav', 'aria-label': 'Mục chính' }, TABS.map(([n, i, t]) =>
  h('button', { class: 'k ' + (page.name === n ? 'dn' : 'g'), 'aria-current': page.name === n ? 'page' : null, onclick: () => go(n) }, icon(i, 22), h('span', {}, t))));
const segs = (list, cur, pick) => h('div', { class: 'tabs rec', role: 'group' }, list.map(([v, t]) =>
  h('button', { class: v === cur ? 'k s' : 'flat', 'aria-pressed': String(v === cur), onclick: () => pick(v) }, t)));
const toggle = (label, on, flip, sub) => h('label', { class: 'row', style: 'cursor:pointer' },
  h('span', { class: 't' }, label, sub && h('span', { class: 'sub' }, sub)),
  h('input', { type: 'checkbox', class: 'sw', checked: on, onchange: e => flip(e.target.checked, e.target) }));
const choose = (label, list, cur, f, plain) => {
  const now = h('span', { class: 'one' }, list.find(([v]) => v === cur)?.[1] ?? cur);
  const s = opens(h('button', { class: 'k s sc' }, now, icon('down', 16, 2.2)), label, list, cur, (v, t) => { now.textContent = t; f(v); });
  return plain ? s : h('div', { class: 'row' }, h('span', { class: 't' }, label), s);
};
/** Makes a button open the app's own menu: `list` is [value, text] pairs, `f` hears about a new choice. */
function opens(b, label, list, cur, f) {
  const say = () => b.setAttribute('aria-label', `${label}: ${list.find(([v]) => v === cur)?.[1] ?? cur}`);
  say(); b.setAttribute('aria-haspopup', 'listbox'); b.setAttribute('aria-expanded', 'false');
  b.addEventListener('click', () => {
    const shut = () => { veil.remove(); b.setAttribute('aria-expanded', 'false'); if (b.isConnected) b.focus({ preventScroll: true }); };
    const items = list.map(([v, t]) => h('button', { class: 'mi', role: 'option', 'aria-selected': String(v === cur), onclick: () => { shut(); if (v !== cur) { cur = v; say(); f(v, t); } } }, h('span', { class: 'one' }, t), v === cur && icon('check', 20, 2.8)));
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
    box.classList.add(down ? 'dw' : 'up');
    const on = items[Math.max(0, list.findIndex(([v]) => v === cur))];
    on.focus({ preventScroll: true }); box.scrollTop = on.offsetTop - box.clientHeight / 2 + 24;
  });
  return b;
}
// ---- languages ----

const NAMES = { vi: 'Việt', en: 'Anh', es: 'Tây Ban Nha', it: 'Ý', pt: 'Bồ Đào Nha', zh: 'Trung', yue: 'Quảng Đông', ja: 'Nhật', ko: 'Hàn', th: 'Thái', lo: 'Lào', km: 'Khmer', my: 'Miến Điện', id: 'Indonesia', ms: 'Mã Lai', fr: 'Pháp', de: 'Đức', ru: 'Nga', uk: 'Ukraina', be: 'Belarus', nl: 'Hà Lan', sv: 'Thụy Điển', no: 'Na Uy', da: 'Đan Mạch', is: 'Iceland', af: 'Afrikaans', pl: 'Ba Lan', cs: 'Séc', sk: 'Slovakia', hu: 'Hungary', fi: 'Phần Lan', et: 'Estonia', lt: 'Litva', lv: 'Latvia', ro: 'Romania', sq: 'Albania', bg: 'Bulgaria', sr: 'Serbia', hr: 'Croatia', bs: 'Bosnia', sl: 'Slovenia', mk: 'Macedonia', el: 'Hy Lạp', tr: 'Thổ Nhĩ Kỳ', az: 'Azerbaijan', ar: 'Ả Rập', he: 'Do Thái', fa: 'Ba Tư', 'ku-Kurmanji': 'Kurd (Kurmanji)', 'ku-Sorani': 'Kurd (Sorani)', hi: 'Hindi', mr: 'Marathi', ur: 'Urdu', bn: 'Bengal', gu: 'Gujarat', pa: 'Punjab', si: 'Sinhala', or: 'Odia', as: 'Assam', ta: 'Tamil', te: 'Telugu', kn: 'Kannada', ml: 'Malayalam', ka: 'Gruzia', hy: 'Armenia', kk: 'Kazakh', ky: 'Kyrgyz', uz: 'Uzbek', tg: 'Tajik', tk: 'Turkmen', tt: 'Tatar', ba: 'Bashkir', mn: 'Mông Cổ', am: 'Amhara' };
const tongue = c => 'Tiếng ' + (NAMES[c] ?? c);
/** "auto" and what it covers. */
const listen = () => S.langs.length > 1 ? { auto: S.langs.length === 2 ? S.langs.map(c => NAMES[c]).join(', ') : `${S.langs.length} thứ tiếng`, ...Object.fromEntries(S.langs.map(c => [c, tongue(c)])) } : { auto: tongue(S.langs[0]) };
let tongues = { all: [], loading: '', pct: 0, error: '' };
on('settings', v => { S = B.settings = v; if (page.name === 'home') news(); });
on('langs', v => { const ended = tongues.loading && !v.loading; tongues = v; page.langs?.(ended); if (ended && v.error) toast(v.error); });
const add = async code => { try { tongues = await call('langs', { what: 'add', code }); page.langs?.(); } catch (e) { fail(e); } };

// ---- new versions ----

let up = { phase: 'idle' };
const fresh = () => !!up.version;
function upRow() {
  const at = up.checked ? when(up.checked) : null, pct = ['loading', 'ready', 'installing'].includes(up.phase);
  const sub = { checking: 'Đang xem có bản mới không…', loading: `Đang tải bản ${up.version}, ${up.pct}%`, ready: `Bản ${up.version} đã tải xong.` + (B.os === 'windows' && S.auto_update ? ' Tự cài khi bạn nghỉ tay.' : ''), installing: B.os === 'windows' ? 'Đang cài. BlitzFlow sẽ tự mở lại.' : 'Đang chờ Android cài.', error: up.text, found: `Có bản ${up.version}.` }[up.phase]
    ?? (at ? `Bản mới nhất. Xem lúc ${at.time}, ${at.day.toLowerCase()}.` : 'Chưa kiểm tra bản mới.');
  const busy = ['checking', 'loading', 'installing'].includes(up.phase);
  return h('div', { class: 'row', id: 'up', style: 'min-height:66px' }, h('span', { class: 't' }, `BlitzFlow ${B.version}`, h('span', { class: 'sub', role: 'status', style: `display:block;padding-bottom:8px${up.phase === 'error' ? ';color:#FFB09C' : ''}` }, sub)),
    pct && up.phase === 'loading' ? h('progress', { max: 100, value: up.pct, 'aria-label': 'Đang tải' }) : !busy && h('button', { class: fresh() ? 'k s' : 'k s g', style: 'height:38px;margin-bottom:4px;padding:0 14px;flex:none', onclick: () => run('update', { what: fresh() ? 'go' : 'check' }).catch(() => {}) },
      fresh() ? up.installs ? up.phase === 'error' ? 'Thử lại' : 'Cập nhật' : 'Mở trang tải' : 'Kiểm tra'));
}
on('update', v => {
  up = v;
  document.getElementById('up')?.replaceWith(upRow());
  document.getElementById('gear')?.setAttribute('aria-label', fresh() ? 'Cài đặt, có bản mới' : 'Cài đặt');
});
on('oops', fail);

/** Asks once more on the button itself before deleting. */
function sure(btn, act) {
  let armed = false;
  btn.addEventListener('click', () => {
    if (armed) return act();
    armed = true;
    const old = [...btn.childNodes];
    btn.classList.replace('g', 'c'); btn.replaceChildren('Xóa hẳn?');
    setTimeout(() => { armed = false; btn.classList.replace('c', 'g'); btn.replaceChildren(...old); }, 2500);
  });
  return btn;
}
function copyButton(text, id, cls = 'ib dim cp') {
  const b = h('button', { class: cls, 'aria-label': 'Sao chép', title: 'Sao chép', onclick: async () => {
    await run('copy', { text, id });
    b.classList.add('ok'); b.replaceChildren(icon('check'));
    setTimeout(() => { b.classList.remove('ok'); b.replaceChildren(icon('copy')); }, 1300);
  } }, icon('copy'));
  return b;
}
function entry(i) {
  const w = when(i.id);
  const retry = h('button', { class: 'k s', style: 'height:36px;margin:12px 0 4px;padding:0 13px;font-size:14px;flex:none', onclick: async () => {
    retry.replaceChildren('Đang thử'); retry.disabled = true;
    await quiet(run('retry', { id: i.id }));
    again();
  } }, 'Thử lại');
  return h('li', { class: 'it' },
    h('button', { class: 'o', onclick: () => go('item', { id: i.id, back: page }) },
      h('span', { class: 'cl' }, i.failed ? 'Chưa nghe ra đoạn này' : i.text),
      h('span', { class: 'meta' }, w.time, i.app && ` · ${i.app}`, i.failed && ` · ${long(i.secs)}`, i.ai && ' · AI', i.loose && [' · ', h('b', {}, 'chưa dán')])),
    i.failed ? retry : copyButton(i.text, i.id));
}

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

const talkKey = () => h('div', { class: 'hole talk', id: 'talk' }, h('button', { class: 'big', 'aria-label': 'Giữ để nói, thả để dán', ...holdProps() },
  h('span', { class: 'cap' }, h('span', { class: 'kl' }, icon(mobile() ? 'mic' : 'caps', 18), h('span', {}, mobile() ? 'Micro' : combo('hold')), h('span', { class: 'led' })), h('span', { class: 'd', id: 'legend' }, 'Giữ để nói'))));

/** The yellow light over the whole window while the microphone is open. Changes in place so the held key is never replaced. */
function light() {
  const on = talk.phase === 'listening', busy = talk.phase === 'writing';
  root.classList.toggle('on', on);
  const hole = document.getElementById('talk'), l = document.getElementById('legend');
  hole?.classList.toggle('on', on);
  hole?.classList.toggle('lit', on);
  if (l) l.textContent = on ? talk.free ? 'Bấm để xong' : 'Thả để xong' : busy ? 'Đang viết…' : 'Giữ để nói';
  const w = document.getElementById('words');
  if (w) w.replaceChildren(words.length ? h('p', { class: 'd' }, words.map(x => h('span', { style: `font-stretch:${Math.round(66 + x.v * 56)}%;font-weight:${Math.round(380 + x.v * 480)}` }, x.t)))
    : h('p', { class: 'wait' }, 'Cứ nói tự nhiên, chữ sẽ hiện ở đây.'));
}
const flood = () => h('div', { class: 'flood win lit', 'aria-live': 'polite' },
  h('div', { class: 'bar', style: 'padding-right:20px;gap:9px;font-weight:650' }, mark(20, '#0B2E27', true), h('span', { style: 'flex:1' }, 'Đang nghe'), h('span', { id: 'time', style: 'font-variant-numeric:tabular-nums' }, '0:00')),
  h('div', { class: 'words', id: 'words' }),
  h('div', { class: 'acts' },
    h('button', { class: 'k c', onclick: () => call('talk', { what: 'cancel' }) }, !mobile() && h('small', {}, 'Esc'), 'Hủy'),
    h('button', { class: 'k', onclick: () => call('talk', { what: 'free' }) }, !mobile() && h('small', { style: 'color:#46605A' }, 'Space'), 'Rảnh tay')));
setInterval(() => { const t = document.getElementById('time'); if (t && talk.phase === 'listening') t.textContent = clock((Date.now() - began) / 1000); }, 250);

// ---- pages ----

const pages = {
  async home() {
    const { items, today } = await call('history', { q: '', skip: 0, n: 30 });
    const recent = items[0] && when(items[0].id).days === 0;
    return [bar(), h('section', { class: 'pg' },
      h('div', { style: 'flex:none;height:44px;display:flex;align-items:center;justify-content:space-between' },
        h('button', { class: 'link h', style: 'font-size:22px;font-weight:750;color:var(--fg)', 'aria-label': 'Mở toàn bộ lịch sử', onclick: () => go('history') }, recent || !items.length ? 'Hôm nay' : 'Gần đây', icon('next', 20, 2.2)),
        h('button', { class: 'link', 'aria-label': 'Thống kê', onclick: () => go('stats') }, `${num(today)} từ`, icon('next', 16))),
      items.length ? h('ul', { class: 'grow fade', style: 'padding-bottom:14px' }, items.map(entry))
        : h('div', { class: 'grow' }, h('div', { class: 'empty' }, h('p', { class: 'h' }, 'Chưa có câu nào'), h('p', { class: 'sub', style: 'font-size:16px;line-height:22px' }, mobile() ? 'Chạm vào ô gõ chữ ở app bất kỳ, nút BlitzFlow sẽ hiện ra. Chạm nút để nói.' : `Đặt con trỏ vào ô cần gõ, giữ ${combo('hold')} rồi nói.`)))),
      h('div', { style: 'flex:none;height:44px;display:flex;align-items:center;justify-content:space-between;padding:0 20px' },
        pick('globe', { ...listen(), more: 'Thêm ngôn ngữ…' }, S.lang, v => v === 'more' ? go('langs', { from: 'home' }) : set({ lang: v }).then(again), 'Ngôn ngữ'),
        S.ai ? h('button', { class: 'link', onclick: () => go('write', { tab: 'ai' }) }, icon('write', 17), 'AI đang bật') : h('span', { class: 'sub' }, 'Chạy trên máy')),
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
      if (!n) list.append(h('li', { class: 'sub', style: 'padding-top:16px;font-size:16px' }, page.q ? 'Không có câu nào khớp.' : 'Chưa có câu nào.'));
    };
    list.addEventListener('scroll', () => { if (list.scrollTop + list.clientHeight > list.scrollHeight - 300) quiet(load()); });
    await load(true);
    let t;
    return [bar(() => go('home'), 'Lịch sử'), h('div', { class: 'pg' },
      h('input', { class: 'in', type: 'search', id: 'find', style: 'height:46px;flex:none;margin-top:4px', placeholder: 'Tìm chữ hoặc tên app', 'aria-label': 'Tìm trong lịch sử', value: page.q ?? '', oninput: e => { page.q = e.target.value; clearTimeout(t); t = setTimeout(() => quiet(load(true)), 160); } }), list)];
  },

  async item() {
    const i = await call('item', { id: page.id }), w = when(i.id), back = () => go(page.back?.name ?? 'home', page.back);
    const tab = i.failed ? 'raw' : page.tab ?? 'clean';
    const size = i.text.length < 60 ? [32, 39] : i.text.length < 160 ? [23, 30] : [18, 25];
    const area = h('textarea', { class: 'paper sel', 'aria-label': 'Sửa chữ', spellcheck: 'false', style: `font-size:${size[0]}px;line-height:${size[1]}px`, value: i.text, oninput: () => { save.hidden = area.value === i.text; } });
    const save = h('button', { class: 'k g s2', style: 'height:38px;flex:none;align-self:flex-end;margin-bottom:6px', hidden: true, onclick: async () => {
      const p = await run('edit', { id: i.id, text: area.value.trim() });
      i.text = area.value.trim(); save.hidden = true;
      if (p) toast(`Lần sau viết “${p.from}” thành “${p.to}”?`, 'Nhớ', async () => { B.dict.unshift(p); await run('put', { what: 'dict', list: B.dict }); }, 9000);
    } }, 'Lưu sửa');
    const raw = h('div', { class: 'grow sel' }, i.words.length ? h('p', { class: 'd', style: 'display:flex;flex-wrap:wrap;gap:0 .22em;font-size:34px;line-height:1.06;letter-spacing:-.02em' }, i.words.map(x => h('span', { style: `font-stretch:${Math.round(66 + x.v * 56)}%;font-weight:${Math.round(380 + x.v * 480)}` }, x.t)))
      : h('p', { style: 'font-size:17px;line-height:23px' }, i.failed ? 'Chưa nghe ra chữ nào. Nghe lại bản ghi hoặc thử nhận dạng lại.' : 'Chữ này do AI viết, không có lời nói.'));
    let player;
    const play = h('button', { class: 'k s', 'aria-label': 'Nghe lại', style: 'flex:none;width:46px;height:44px;padding:0', onclick: async () => {
      if (player) { player.pause(); player = null; play.replaceChildren(icon('play', 22)); return; }
      const u = URL.createObjectURL(new Blob([await run('audio', { id: i.id })], { type: 'audio/wav' }));
      player = new Audio(u);
      play.replaceChildren(icon('stop', 22));
      const bars = [...root.querySelectorAll('.wv i')];
      player.ontimeupdate = () => { if (player) bars.forEach((b, n) => { b.style.background = n / bars.length <= player.currentTime / player.duration ? '#F9FCF4' : '#4FAE92'; }); };
      player.onended = () => { player = null; play.replaceChildren(icon('play', 22)); URL.revokeObjectURL(u); };
      leave = () => { player?.pause(); URL.revokeObjectURL(u); };
      player.play().catch(fail);
    } }, icon('play', 22));
    const redo = h('button', { class: 'k g', style: 'height:46px;font-size:15px', disabled: !i.audio, onclick: async () => { redo.replaceChildren('Đang nghe lại'); await quiet(run('retry', { id: i.id })); again(); } }, icon('redo'), 'Nhận dạng lại');
    return [bar(back, `${w.day}, ${w.time}${i.app ? ' · ' + i.app : ''}`),
      h('div', { class: 'pg', style: 'gap:12px;padding-bottom:20px' },
        !i.failed && segs([['clean', 'Đã gọn'], ['raw', 'Lời gốc']], tab, t => go('item', { ...page, tab: t })),
        h('div', { class: 'plate', style: 'flex:1;min-height:0;padding:16px 18px 10px 20px;display:flex;flex-direction:column;margin-bottom:10px' }, tab === 'clean' ? [h('div', { style: 'flex:1;min-height:0' }, area), save] : raw),
        i.audio && h('div', { class: 'rec', style: 'flex:none;height:62px;border-radius:20px;padding:0 16px 4px 10px;box-sizing:border-box;display:flex;align-items:center;gap:16px' }, play,
          h('div', { class: 'wv', style: 'flex:1;height:44px', 'aria-hidden': 'true' }, i.bars.map(b => h('i', { style: `width:4px;border-radius:2px;background:#4FAE92;height:${Math.round(4 + b * 38)}px` }))),
          h('span', { class: 'sub', style: 'font-weight:600' }, clock(i.secs))),
        !i.failed && h('button', { class: 'k', style: 'height:50px;flex:none;margin-bottom:4px;font-size:17px', onclick: async e => { const b = e.currentTarget; await run('copy', { text: area.value, id: i.id }); b.replaceChildren(icon('check'), 'Đã chép'); } }, icon('copy'), 'Sao chép'),
        h('div', { style: 'flex:none;display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px' },
          redo, sure(h('button', { class: 'k g', style: 'height:46px;font-size:15px' }, icon('trash'), 'Xóa'), async () => { await run('remove', { id: i.id }); back(); })))];
  },

  async notes() {
    const tab = page.tab ?? 'notes', head = h('div', { style: 'flex:none;padding:0 20px' }, segs([['notes', 'Ghi chú'], ['meets', 'Cuộc họp']], tab, t => go('notes', { tab: t })));
    if (tab === 'meets') {
      const m = await call('meetings');
      const flip = async () => { await run('meet', { what: m.rec ? 'stop' : 'start', id: 0, text: '', on: false }); again(); };
      const t0 = Date.now() - (m.rec?.secs ?? 0) * 1000, time = h('span', { style: 'font-variant-numeric:tabular-nums' }, m.rec ? clock(m.rec.secs) : '');
      if (m.rec) { const t = setInterval(() => { time.textContent = clock((Date.now() - t0) / 1000); }, 500); leave = () => clearInterval(t); }
      return [bar(), head, h('div', { class: 'pg' },
        h('div', { class: 'hole' + (m.rec ? ' on lit' : ''), style: 'height:140px;flex:none;margin-top:14px;padding-bottom:13px' }, h('button', { class: 'big', 'aria-pressed': String(!!m.rec), onclick: flip },
          h('span', { class: 'cap', style: 'display:flex;flex-direction:column;justify-content:space-between;padding:13px 20px 10px 21px' }, h('span', { class: 'kl' }, icon('people', 20), h('span', {}, m.rec ? time : 'Ghi cả bạn và bên kia'), h('span', { class: 'led' })), h('span', { class: 'd', style: 'font-size:28px;line-height:36px;font-weight:800;font-stretch:110%;letter-spacing:-.03em;white-space:nowrap' }, m.rec ? 'Bấm để dừng' : 'Ghi cuộc họp')))),
        m.rec?.alone && h('p', { class: 'sub', style: 'flex:none;margin-top:8px' }, `Chỉ ghi được tiếng bạn. ${m.rec.alone}`),
        h('ul', { class: 'grow fade', style: 'margin-top:14px;padding-bottom:16px' }, m.list.map(x => {
          const top = Math.max(.1, ...x.me, ...x.them), w = when(x.id);
          return h('li', { style: 'border-top:1px solid var(--ln)' }, h('button', { class: 'o', style: 'width:100%;display:flex;align-items:center;gap:14px;padding:12px 0;border:0;background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onclick: () => go('meet', { id: x.id }) },
            h('span', { style: 'flex:1;min-width:0' }, h('span', { class: 'one', style: 'display:block;font-size:17px;line-height:22px;font-weight:650' }, x.title), h('span', { class: 'sub', style: 'display:block' }, x.busy ? 'Đang viết ra chữ' : `${w.day} · ${long(x.secs)}`)),
            h('span', { class: 'wv', 'aria-hidden': 'true', style: 'width:88px;height:36px;margin-right:6px' }, x.me.map((a, n) => [a, x.them[n]]).filter((_, n) => n % 3 === 0).map(([a, b]) => h('i', { style: `width:4px;border-radius:2px;height:${Math.round(4 + Math.max(a, b) / top * 30)}px;background:${a > b ? '#F3F6EC' : '#4FAE92'}` })))));
        }), !m.list.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, mobile() ? 'Đặt điện thoại gần người nói. Android chỉ cho ghi qua micro.' : 'Bấm khi bắt đầu họp. Xong, BlitzFlow viết lại ai nói gì ngay trên máy.'))), nav()];
    }
    const area = h('textarea', { class: 'paper sel', id: 'draft', 'aria-label': 'Ghi chú mới', placeholder: mobile() ? 'Gõ ghi chú' : `Gõ, hoặc giữ ${combo('hold')} để nói`, style: 'height:92px;font-size:23px;line-height:30px', value: page.text ?? localStorage.draft ?? '', oninput: () => { if (!page.edit) localStorage.draft = area.value; } });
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
          page.edit && [h('button', { class: 'flat', style: 'height:42px;padding:0 10px;color:#0B2E27', onclick: () => go('notes') }, 'Thôi'), sure(h('button', { class: 'k g s2', style: 'height:42px', 'aria-label': 'Xóa ghi chú' }, icon('trash')), async () => { await keep(B.notes.filter(n => n.id !== page.edit)); go('notes'); })],
          h('button', { class: 'k g s2', style: 'height:42px', onclick: () => quiet(save()) }, page.edit ? 'Lưu' : 'Lưu ghi chú'))),
      h('ul', { class: 'pg grow fade', style: 'display:block;padding-bottom:16px' }, B.notes.map(n => h('li', { class: 'it' },
        h('button', { class: 'o', onclick: () => go('notes', { edit: n.id, text: n.text }) }, h('span', { class: 'cl', style: '-webkit-line-clamp:3' }, n.text), h('span', { class: 'meta' }, `${when(n.id).day}, ${when(n.id).time}`)), copyButton(n.text)))), nav()];
  },

  async meet() {
    const m = (await call('meetings')).list.find(x => x.id === page.id);
    if (!m) { page = { name: 'notes', tab: 'meets' }; return pages.notes(); }
    const tab = page.tab ?? 'sum', me = m.me.reduce((a, b) => a + b, 0), all = me + m.them.reduce((a, b) => a + b, 0) || 1, pc = Math.round(me / all * 100), top = Math.max(.1, ...m.me, ...m.them);
    const ask = (what, extra = {}) => run('meet', { what, id: m.id, text: '', on: false, ...extra });
    const sumBtn = h('button', { class: 'k g', style: 'height:46px;width:100%;margin:14px 0 6px', onclick: async () => {
      if (!S.ai) return go('write', { tab: 'ai' });
      sumBtn.replaceChildren(mark(20, '#F3F6EC', true), 'Đang tóm tắt'); sumBtn.disabled = true;
      await quiet(ask('sum')); again();
    } }, icon('write'), S.ai ? 'Tóm tắt bằng AI' : 'Bật AI để tóm tắt');
    const q = h('input', { class: 'in sel', placeholder: 'Hỏi về cuộc họp này', 'aria-label': 'Hỏi về cuộc họp này', style: 'height:50px' });
    const sum = () => [
      h('div', { style: 'margin-top:14px;display:flex;justify-content:space-between;font-size:14px;line-height:18px' }, h('span', { style: 'font-weight:650' }, `Bạn nói ${pc}%`), h('span', { class: 'sub' }, long(m.secs))),
      h('div', { class: 'wv', role: 'img', 'aria-label': `Bạn nói ${pc}%, bên kia ${100 - pc}%`, style: 'height:84px;margin:4px 6px' }, m.me.map((a, n) => h('span', { style: 'display:flex;flex-direction:column;width:5px;height:84px' },
        h('span', { style: 'height:42px;display:flex;align-items:flex-end' }, h('i', { style: `width:5px;border-radius:2px 2px 0 0;background:#F3F6EC;height:${Math.round(2 + a / top * 38)}px` })), h('i', { style: `width:5px;border-radius:0 0 2px 2px;background:#4FAE92;height:${Math.round(2 + m.them[n] / top * 38)}px` })))),
      h('div', { style: 'font-size:14px;line-height:18px;font-weight:650;color:#9AD9C2' }, `Bên kia nói ${100 - pc}%`),
      m.summary ? h('p', { class: 'd sel', style: `margin:18px 0 14px;font-size:${m.summary.length > 140 ? 19 : 25}px;line-height:1.24;font-weight:700;letter-spacing:-.015em;text-wrap:pretty` }, m.summary) : sumBtn,
      m.todos.map(t => h('label', { class: 'row', style: 'gap:14px;cursor:pointer' }, h('input', { type: 'checkbox', class: 'ck', checked: t.done, onchange: e => quiet(ask('todo', { text: t.text, on: e.target.checked })) }), h('span', { class: 't', style: 'padding:7px 0' }, t.text, h('span', { class: 'sub', style: 'display:block' }, t.who)))),
      (page.asked ?? []).map(a => h('div', { style: 'margin-top:14px' }, h('p', { style: 'font-weight:650;margin-bottom:6px' }, a.q), h('div', { class: 'msg' }, a.a ?? 'Đang tìm…')))];
    const lines = () => h('div', { style: 'display:flex;flex-direction:column;gap:12px;padding-top:14px' }, m.lines.map(l => h('div', { class: 'bub sel', style: l.me ? 'align-self:flex-end;background:#F3F6EC;color:#0B2E27' : 'align-self:flex-start;background:#06302A' },
      h('div', { style: 'display:flex;justify-content:space-between;gap:16px;font-size:13px;line-height:17px;font-weight:650' }, l.me ? 'Bạn' : 'Bên kia', h('span', { style: 'font-weight:500' }, clock(l.at))), h('div', { style: 'margin-top:3px;font-size:15px;line-height:20px' }, l.text))));
    const all_ = m.lines.map(l => `[${clock(l.at)}] ${l.me ? 'Bạn' : 'Bên kia'}: ${l.text}`).join('\n');
    return [bar(() => go('notes', { tab: 'meets' }), m.title, copyButton(m.summary ? `${m.summary}\n${m.todos.map(t => `- ${t.text} (${t.who})`).join('\n')}\n\n${all_}` : all_, undefined, 'ib')),
      h('div', { style: 'flex:none;padding:0 20px' }, segs([['sum', 'Tóm tắt'], ['talk', 'Lời thoại']], tab, t => go('meet', { ...page, tab: t }))),
      h('div', { class: 'pg grow', style: 'display:block;padding-bottom:16px' },
        m.error && h('p', { class: 'msg', style: 'margin-top:12px' }, m.error),
        m.busy ? h('div', { class: 'empty', style: 'align-items:flex-start' }, mark(48, '#F3F6EC', true), h('p', { class: 'h' }, 'Đang viết ra chữ'), h('p', { class: 'sub' }, `Bản ghi ${long(m.secs)}. Bạn cứ làm việc khác.`)) : tab === 'sum' ? sum() : lines(),
        !m.busy && h('div', { style: 'display:flex;gap:8px;margin-top:18px' },
          !m.lines.length && h('button', { class: 'k g s2', onclick: async () => { quiet(ask('again')); setTimeout(again, 200); } }, 'Nhận dạng lại'),
          sure(h('button', { class: 'k g s2' }, icon('trash'), 'Xóa cuộc họp'), async () => { await ask('delete'); go('notes', { tab: 'meets' }); }))),
      S.ai && m.lines.length > 0 && tab === 'sum' && h('form', { style: 'flex:none;padding:10px 20px 20px;display:grid;grid-template-columns:minmax(0,1fr) 54px;gap:10px;align-items:start', onsubmit: async e => {
        e.preventDefault();
        const text = q.value.trim(); if (!text) return;
        const a = { q: text }; page.asked = [...page.asked ?? [], a];
        again();
        a.a = await call('meet', { what: 'ask', id: m.id, text, on: false }).catch(String);
        if (page.name === 'meet') again();
      } }, q, h('button', { class: 'k', 'aria-label': 'Gửi câu hỏi', style: 'height:46px;padding:0' }, icon('send', 24)))];
  },

  async words() {
    const tab = page.tab ?? 'dict', head = h('div', { style: 'flex:none;padding:0 20px' }, segs([['dict', 'Từ điển'], ['snips', 'Đoạn tắt']], tab, t => go('words', { tab: t })));
    const keep = async (what, list) => { await run('put', { what, list }); B[what] = list; again(); };
    const label = 'display:flex;flex-direction:column;gap:6px;font-size:14px;line-height:18px;font-weight:600';
    if (tab === 'dict') {
      const a = h('input', { class: 'in', placeholder: 'đíp loi', style: 'height:48px;font-weight:400' }), b = h('input', { class: 'in', placeholder: 'deploy', style: 'height:48px;font-weight:400' });
      return [bar(), head, h('form', { style: 'flex:none;padding:12px 20px;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) 50px;gap:10px;align-items:end', onsubmit: async e => {
        e.preventDefault();
        const to = b.value.trim(), from = a.value.trim();
        if (!to) return b.focus();
        await quiet(keep('dict', [{ from, to }, ...B.dict.filter(p => p.to !== to || p.from !== from)]));
      } }, h('label', { style: label }, 'Nghe được', a), h('label', { style: label }, 'Viết thành', b), h('button', { class: 'k', 'aria-label': 'Thêm từ', style: 'height:44px;margin-bottom:5px;padding:0' }, icon('plus', 22))),
      h('ul', { class: 'pg grow fade', style: 'display:block;padding-bottom:16px' }, B.dict.map((p, n) => h('li', { class: 'row', style: 'min-height:56px;gap:8px' },
        h('span', { class: 'one', style: 'width:104px;flex:none;color:var(--fg2)' }, p.from || 'tên riêng'), h('span', { style: 'flex:1;min-width:0;display:flex' }, h('span', { class: 'k s d', style: 'cursor:default;max-width:100%;height:38px;margin-bottom:4px;padding:0 14px;font-size:18px;font-weight:800;font-stretch:106%;letter-spacing:-.015em' }, h('span', { class: 'one' }, p.to))),
        h('button', { class: 'ib dim', 'aria-label': `Xóa ${p.to}`, onclick: () => quiet(keep('dict', B.dict.filter((_, j) => j !== n))) }, icon('close', 18)))),
        !B.dict.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, 'Thêm tên người, tên dự án, từ tiếng Anh hay dùng. BlitzFlow sẽ chú ý nghe những từ này. Để trống ô đầu nếu chỉ cần nhớ cách viết.')), nav()];
    }
    if (page.edit != null) {
      const p = B.snips[page.edit] ?? { from: '', to: '' }, a = h('input', { class: 'in', value: p.from, placeholder: 'số tài khoản', style: 'height:48px;font-weight:400' }), b = h('textarea', { class: 'in sel', placeholder: 'Đoạn chữ sẽ được dán ra', style: 'height:190px;padding:12px 14px;resize:none;font-weight:400;line-height:22px', value: p.to });
      return [bar(() => go('words', { tab }), 'Đoạn tắt'), h('form', { class: 'pg', style: 'gap:16px;padding-bottom:20px', onsubmit: async e => {
        e.preventDefault();
        const n = { from: a.value.trim(), to: b.value.trim() };
        if (!n.from) return a.focus(); if (!n.to) return b.focus();
        const list = [...B.snips]; list.splice(page.edit, page.edit < list.length ? 1 : 0, n);
        page = { name: 'words', tab }; await quiet(keep('snips', list));
      } }, h('label', { style: label + ';margin-top:8px' }, 'Khi nói', a), h('label', { style: label }, 'Thì dán', b), h('span', { style: 'flex:1' }), h('button', { class: 'k', style: 'height:50px;flex:none;margin-bottom:6px' }, 'Lưu'),
        B.snips[page.edit] && sure(h('button', { type: 'button', class: 'k g', style: 'height:46px;flex:none' }, icon('trash'), 'Xóa'), () => { const n = page.edit; page = { name: 'words', tab }; quiet(keep('snips', B.snips.filter((_, j) => j !== n))); }))];
    }
    return [bar(), head, h('ul', { class: 'pg grow', style: 'display:block;margin-top:14px' }, B.snips.map((p, n) => h('li', { style: 'border-top:1px solid var(--ln);padding:11px 0 12px' },
      h('button', { class: 'k s d', style: 'height:36px;padding:0 13px;font-size:18px;font-weight:750;max-width:100%', onclick: () => go('words', { tab, edit: n }) }, h('span', { class: 'one' }, p.from)), h('p', { class: 'cl sub', style: 'margin-top:10px;font-size:15px;line-height:20px' }, p.to))),
      !B.snips.length && h('li', { class: 'sub', style: 'font-size:16px;line-height:22px' }, 'Nói một cụm ngắn, dán ra cả đoạn dài. Ví dụ nói “địa chỉ nhà” để dán địa chỉ đầy đủ.')),
      h('div', { style: 'flex:none;padding:8px 20px 10px' }, h('button', { class: 'k g', style: 'width:100%;height:46px', onclick: () => go('words', { tab, edit: B.snips.length }) }, icon('plus'), 'Thêm đoạn tắt')), nav()];
  },

  async write() {
    const tab = page.tab ?? 'tidy', body = await writeTabs[tab]();
    return [bar(), h('div', { style: 'flex:none;padding:0 20px' }, segs([['tidy', 'Làm gọn'], ['tone', 'Giọng'], ['tpl', 'Mẫu'], ['ai', 'AI']], tab, t => go('write', { tab: t }))), ...body, nav()];
  },

  async stats() {
    const s = await call('stats'), days = s.days, f = n => n === 0 ? 0 : n < 300 ? 1 : n < 600 ? 2 : n < 900 ? 3 : 4;
    const name = i => i === 29 ? 'Hôm nay' : days[i][0].split('-').slice(1).reverse().map(Number).join('/');
    const label = h('span', { style: 'font-weight:650', 'aria-live': 'polite' }, `Hôm nay, ${num(days[29][1])} từ`), colors = ['#F3F6EC', '#9AD9C2', '#4FAE92', '#24806A'];
    const total = num(s.total);
    const cells = days.map(([d, n], i) => h('button', { class: `dk l${f(n)}${i === 29 ? ' on' : ''}`, style: 'height:36px', 'aria-label': `${name(i)}, ${num(n)} từ`, onclick: e => { cells.forEach(c => c.classList.remove('on')); e.currentTarget.classList.add('on'); label.textContent = `${name(i)}, ${num(n)} từ`; } }, String(+d.slice(8))));
    const fact = (a, b) => h('div', {}, h('dt', { class: 'sub' }, a), h('dd', { class: 'd', style: 'font-size:22px;line-height:28px;font-weight:750;letter-spacing:-.015em' }, b));
    return [bar(() => go('home'), 'Thống kê'), h('div', { class: 'pg grow', style: 'display:block;padding-bottom:18px' },
      h('p', { class: 'd', style: `margin-left:-3px;font-size:${Math.min(77, Math.floor(420 / Math.max(total.length, 4)))}px;line-height:1;font-weight:900;font-stretch:125%;letter-spacing:-.022em` }, total), h('p', { style: 'margin-top:4px;font-size:18px;line-height:24px;font-weight:500' }, 'từ bạn đã nói thay vì gõ'),
      h('div', { style: 'display:flex;align-items:center;justify-content:space-between;height:24px;margin:14px 0 8px;font-size:14px' }, label, h('span', { class: 'sub', style: 'display:flex;align-items:center;gap:4px' }, 'Ít', [0, 1, 2, 3, 4].map(i => h('i', { class: `l${i} sq`, style: 'width:12px;height:12px;border-radius:3px' })), 'Nhiều')),
      h('div', { style: 'display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:12px 7px' }, cells),
      h('dl', { style: 'margin-top:20px;display:grid;grid-template-columns:1fr 1fr;column-gap:20px;border-top:1px solid var(--ln);padding-top:10px' }, fact('Tốc độ nói', s.per_minute ? `${s.per_minute} từ/phút` : 'Chưa có'), fact('Dùng liên tục', `${s.streak} ngày`)),
      s.apps.length > 0 && h('ul', { 'aria-label': 'Nói nhiều nhất ở', style: 'margin-top:12px;border-top:1px solid var(--ln);padding-top:12px;display:flex;gap:4px;font-size:14px;line-height:18px' }, s.apps.map(([a, p], i) => h('li', { style: `flex:${Math.max(p, 14)};min-width:0` }, h('span', { style: `display:block;height:16px;border-radius:5px;margin-bottom:6px;background:${colors[i]}` }), h('span', { class: 'one', style: 'display:block' }, a || 'Không rõ'), h('strong', { style: 'font-weight:650' }, `${p}%`)))))];
  },

  async settings() {
    const mics = mobile() ? [] : await call('mics').catch(() => []), hint = h('p', { class: 'sub', style: 'min-height:19px;margin:12px 0 10px' }, B.os === 'windows' ? 'Bấm một dòng rồi nhấn phím mới.' : 'Giữ phím để nói, thả để dán.');
    const ROWS = [['Tab', 'QWERTYUIOP'], ['CapsLock', 'ASDFGHJKL'], ['Shift', 'ZXCVBNM', 'Shift'], ['Ctrl', 'Win', 'Alt', 'Space', 'Alt', 'Win', 'Ctrl']];
    const wide = { Tab: 1.5, CapsLock: 1.8, Shift: 2.2, Space: 5.4, Ctrl: 1.4, Win: 1.2, Alt: 1.2 };
    const caps = ROWS.map(r => r.flatMap(k => k.length > 1 && k === k.toUpperCase() && !wide[k] ? [...k] : [k]));
    const board = h('div', { class: 'rec', 'aria-hidden': 'true', style: 'flex:none;border-radius:18px;padding:9px 9px 13px;display:flex;flex-direction:column;gap:6px' }, caps.map(r => h('div', { style: 'display:flex;gap:4px' }, r.map(k => h('span', { class: 'mk1', 'data-k': k, style: `flex:${wide[k] ?? 1} 0 0;height:17px` })))));
    const shine = which => { const n = new Set(); board.querySelectorAll('[data-k]').forEach(e => { const y = keys(which).includes(e.dataset.k) && !n.has(e.dataset.k); if (y) n.add(e.dataset.k); e.classList.toggle('hi', y); }); };
    const rows = [['hold', 'Giữ để nói'], ['hands_free', 'Rảnh tay'], ['command', 'Ra lệnh cho AI'], ['paste_last', 'Dán lại câu cuối']].map(([w, t]) => h('button', { class: 'row', style: 'width:100%;border:0;border-top:1px solid var(--ln);background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onfocus: () => shine(w), onclick: async e => {
      shine(w);
      if (B.os !== 'windows') return;
      const b = e.currentTarget.lastChild, old = [...b.childNodes];
      b.replaceChildren(h('span', { class: 'sub' }, 'Nhấn phím…'));
      try { const k = await call('ask_keys'); if (await set({ binds: { ...S.binds, [w]: k } })) return again(); } catch (x) { fail(x); }
      b.replaceChildren(...old);
    } }, h('span', { class: 't' }, t, w === 'hold' && h('span', { class: 'sub' }, 'Bấm hai lần để khỏi giữ, bấm lần nữa để dán.')), h('span', { style: 'display:flex;gap:5px' }, keys(w).map(k => h('kbd', { class: 'k s g', style: 'height:29px;margin-bottom:4px;padding:0 9px;font-size:13px;white-space:nowrap' }, nice(k))))));
    shine('hold');
    const days = [['0', 'Không giữ'], ['7', '7 ngày'], ['30', '30 ngày']], texts = [['7', '7 ngày'], ['30', '30 ngày'], ['365', '1 năm'], ['0', 'Mãi mãi']];
    return [bar(() => go('home'), 'Cài đặt'), h('div', { class: 'pg grow', style: 'display:block;padding-bottom:20px' },
      fresh() && upRow(), mobile() ? perms() : [board, hint, rows],
      !mobile() && choose('Micro', [['', 'Theo máy'], ...mics.map(m => [m, m])], S.mic, v => set({ mic: v })),
      h('button', { class: 'row go', onclick: () => go('langs') }, h('span', { class: 't' }, 'Ngôn ngữ'), h('span', { class: 'sub one', style: 'max-width:180px' }, S.langs.map(c => NAMES[c]).join(', ')), icon('next', 18)),
      B.key && costRow('settings'),
      !mobile() && toggle('Nút ở cạnh màn hình', S.show_dock, v => set({ show_dock: v }), 'Đưa chuột sát cạnh để nút trượt ra. Kéo nút để đổi cạnh.'),
      toggle('Tự cập nhật', S.auto_update, v => set({ auto_update: v }), B.os === 'windows' ? 'Tải ngầm và cài khi bạn không dùng máy.' : 'Tự xem có bản mới và báo ở đây.'),
      !mobile() && toggle('Mở cùng máy', S.autostart, async (v, e) => { if (!await set({ autostart: v })) e.checked = !v; }),
      choose('Giữ bản ghi âm', days, String(S.audio_days), v => set({ audio_days: +v })), choose('Giữ chữ', texts, String(S.text_days), v => set({ text_days: +v })),
      !fresh() && upRow(), h('p', { class: 'sub', style: 'border-top:1px solid var(--ln);padding-top:12px' }, `Tiếng nói được nhận dạng ngay trên máy, không gửi đi đâu.`))];
  },

  async cost() {
    const bill = await call('ai_bill'), wait = h('p', { class: 'sub', style: 'margin-top:12px', role: 'status' }, B.key ? 'Đang hỏi OpenRouter…' : 'Chưa có khóa OpenRouter. Đây là số app tự đếm.');
    const big = h('p', { class: 'd', style: 'margin-left:-2px;font-size:54px;line-height:1.05;font-weight:900;font-stretch:112%;letter-spacing:-.03em;overflow-wrap:anywhere' }), facts = h('dl', { class: 'facts' });
    const fact = (a, b) => h('div', {}, h('dt', { class: 'sub' }, a), h('dd', { class: 'd' }, b));
    const show = a => { big.textContent = money(a.month); facts.replaceChildren(fact('Hôm nay', money(a.today)), fact('Từ trước tới nay', money(a.total)), ...a.left == null ? [] : [fact('Hạn mức còn lại', money(a.left))]); };
    show(bill);
    if (B.key) quiet(account(true).then(a => { show(a); wait.textContent = `OpenRouter tính cho khóa này, kể cả khi bạn dùng khóa ở app khác. Ngày mới bắt đầu lúc ${new Date(Date.UTC(2026, 0, 1)).getHours()} giờ.`; }, e => { wait.textContent = `${e} Đây là số app tự đếm.`; }));
    const name = id => models?.find(m => m.id === id)?.name ?? id.split('/').pop();
    return [bar(() => go(...page.from === 'settings' ? ['settings'] : ['write', { tab: 'ai' }]), 'Chi phí AI'), h('div', { class: 'pg grow', style: 'display:block;padding-top:10px;padding-bottom:20px' },
      big, h('p', { style: 'margin-top:4px;font-size:18px;line-height:24px;font-weight:500' }, 'tháng này'), wait, facts,
      h('h2', { class: 'h2', style: 'margin:22px 0 8px' }, 'Theo model'),
      bill.models.map(([id, s]) => h('div', { class: 'row' }, h('span', { class: 't' }, h('span', { class: 'one', style: 'display:block' }, name(id)), h('span', { class: 'sub' }, `${num(s.calls)} lần`)), h('strong', { class: 'usd' }, money(s.usd)))),
      h('p', { class: 'sub', style: 'border-top:1px solid var(--ln);padding-top:12px' }, bill.models.length ? 'Chỉ đếm các lần dùng trong BlitzFlow từ bản 0.1.4. Câu AI trả lời quá chậm có thể vẫn bị tính tiền mà không có ở đây.' : 'Chưa có lần nào. App đếm từ bản 0.1.4, mỗi lần dùng AI sẽ hiện ở đây.'))];
  },

  async langs() {
    tongues = await call('langs', { what: 'state', code: '' });
    const mb = n => `${Math.round(n / 1e6)} MB`, list = h('ul', { class: 'grow', style: 'padding-bottom:20px' });
    const row = l => h('li', { class: 'row', style: 'min-height:54px', 'data-code': l.code }, h('span', { class: 't' }, tongue(l.code)),
      tongues.loading === l.code ? [h('span', { class: 'sub' }, `${tongues.pct}%`), h('progress', { max: 100, value: tongues.pct, 'aria-label': 'Đang tải ' + tongue(l.code) })]
        : l.on ? tongues.all.filter(x => x.on).length > 1 && sure(h('button', { class: 'k s g', style: 'height:36px;margin-bottom:4px;padding:0 12px;flex:none', 'aria-label': 'Bỏ ' + tongue(l.code) }, icon('trash')), async () => { try { tongues = await call('langs', { what: 'drop', code: l.code }); show(); } catch (e) { fail(e); } })
          : [h('span', { class: 'sub' }, l.size ? mb(l.size) : 'Có sẵn'), h('button', { class: 'k s g', style: 'height:36px;margin-bottom:4px;padding:0 14px;flex:none', disabled: !!tongues.loading, 'aria-label': (l.size ? 'Tải ' : 'Thêm ') + tongue(l.code), onclick: () => add(l.code) }, l.size ? 'Tải' : 'Thêm')]);
    const plain = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/gi, 'd').toLowerCase();
    const show = () => {
      const top = list.scrollTop, q = plain(page.q ?? ''), hit = tongues.all.filter(l => plain(tongue(l.code)).includes(q)), order = Object.keys(NAMES);
      const on = hit.filter(l => l.on), off = hit.filter(l => !l.on).sort((a, b) => (b.code === 'vi') - (a.code === 'vi') || order.indexOf(a.code) - order.indexOf(b.code));
      const head = t => h('li', {}, h('h2', { class: 'h2', style: 'margin:14px 0 4px;font-size:17px' }, t));
      list.replaceChildren(...[on.length && head('Đang dùng'), ...on.map(row), on.length > 1 && !q && h('li', { class: 'sub', style: 'padding:10px 0 0' }, 'Khi bạn nói, app tự nhận ra là tiếng nào trong số này. Càng ít thứ tiếng thì nhận càng đúng.'),
        off.length && head('Thêm ngôn ngữ'), ...off.map(row), !hit.length && h('li', { class: 'sub', style: 'padding-top:16px;font-size:16px' }, 'Không có ngôn ngữ này.')].filter(Boolean));
      list.scrollTop = top;
    };
    page.langs = show; show();
    return [bar(() => go(page.from ?? 'settings', page.from === 'welcome' && S.langs.length > 1 ? { told: true } : {}), 'Ngôn ngữ'), h('div', { class: 'pg' },
      h('input', { class: 'in', type: 'search', id: 'find', style: 'height:46px;flex:none;margin-top:4px', placeholder: 'Tìm ngôn ngữ', 'aria-label': 'Tìm ngôn ngữ', value: page.q ?? '', oninput: e => { page.q = e.target.value; show(); } }), list)];
  },

  async welcome() {
    if (!page.told) {
      tongues = await call('langs', { what: 'state', code: '' });
      const vi = tongues.all.find(l => l.code === 'vi'), next = () => go('welcome', { told: true }), box = h('div', { style: 'margin-top:auto;display:flex;flex-direction:column;gap:12px' });
      const show = ended => {
        if (ended && !tongues.error) return next();
        const busy = tongues.loading;
        box.replaceChildren(...busy ? [h('p', { role: 'status', style: 'font-size:18px;font-weight:600' }, `Đang tải ${tongue(busy).toLowerCase()}, ${tongues.pct}%`), h('progress', { class: 'wide', max: 100, value: tongues.pct, 'aria-label': 'Đang tải' })] : [
          h('button', { class: 'k', style: 'height:62px', onclick: () => S.langs.includes('vi') ? next() : add('vi') }, vi?.size ? `Tiếng Việt, tải ${Math.round(vi.size / 1e6)} MB` : 'Tiếng Việt'),
          h('button', { class: 'k g', style: 'height:62px', onclick: next }, 'Tiếng Anh, có sẵn'),
          h('button', { class: 'link', style: 'align-self:center;height:44px', onclick: () => go('langs', { from: 'welcome' }) }, 'Ngôn ngữ khác')]);
      };
      page.langs = show; show();
      return [bar(), h('div', { class: 'pg', style: 'padding-bottom:24px' }, h('h1', { class: 'd', style: 'font-size:41px;line-height:44px;font-weight:850;font-stretch:110%;letter-spacing:-.035em;margin-top:12px;white-space:pre-line' }, 'Bạn nói\ntiếng gì?'), h('p', { class: 'sel', style: 'margin-top:14px;font-size:18px;line-height:25px;text-wrap:balance' }, 'Tải một lần, sau đó nhận dạng ngay trên máy. Thêm tiếng khác trong Cài đặt.'), box)];
    }
    const ok = page.ok, done = async () => { await set({ welcomed: true }); go('home'); };
    const need = mobile() && !(B.perms?.mic && B.perms?.access);
    return [bar(), need ? h('div', { class: 'pg', style: 'padding-bottom:20px' }, h('h1', { class: 'd', style: 'font-size:36px;line-height:40px;font-weight:850;font-stretch:108%;letter-spacing:-.03em;margin-top:12px' }, 'Hai quyền là dùng được'), h('div', { style: 'margin-top:18px' }, perms()), h('span', { style: 'flex:1' }), h('button', { class: 'link', onclick: done }, 'Để sau')) : [
      h('div', { id: 'say', style: 'padding:12px 20px 0;position:relative;z-index:6' }, h('h1', { class: 'd', id: 'head', style: 'font-size:41px;line-height:44px;font-weight:850;font-stretch:110%;letter-spacing:-.035em;white-space:pre-line' }, ok ? 'Nghe rõ\ntừng chữ' : 'Giữ phím này,\nđọc thử'), h('p', { class: 'sel', style: 'margin-top:14px;font-size:20px;line-height:27px;font-weight:500;text-wrap:balance' }, ok || (S.langs.includes('vi') ? '“Hôm nay trời đẹp, mình đi cà phê nhé.”' : S.langs.length === 1 && S.langs[0] === 'en' ? '“It’s a lovely day, let’s get some coffee.”' : 'Nói một câu bất kỳ.')),
        !ok && h('button', { class: 'link', id: 'skip', onclick: done }, 'Bỏ qua')),
      h('div', { class: 'flood lit', style: 'clip-path:none;opacity:0;transition:opacity 200ms;pointer-events:none', id: 'glow' }),
      h('div', { class: 'hole', id: 'talk', style: 'position:absolute;left:-46px;right:-46px;top:max(304px,46%);height:max(430px,60%);border-radius:64px;padding:10px 13px 20px;z-index:6' }, h('button', { class: 'big xl', ...(ok ? { onclick: done } : holdProps()) },
        h('span', { class: 'cap' }, h('span', { style: 'position:absolute;left:41px;top:34px' }, icon(ok ? 'check' : mobile() ? 'mic' : 'caps', 60)), h('span', { class: 'd', style: 'position:absolute;left:41px;top:112px;font-size:34px;line-height:38px;font-weight:800;font-stretch:112%;letter-spacing:-.03em' }, ok ? 'Bắt đầu dùng' : mobile() ? 'Giữ để nói' : combo('hold')))))]];
  },
};

function pick(i, map, cur, f, label) {
  return opens(h('button', { class: 'pick' }, icon(i, 17), h('span', { class: 'one' }, map[cur]), icon('down', 15)), label, Object.entries(map), cur, f);
}
/** Android only: what has to be allowed before the button can appear beside the keyboard. */
function perms() {
  const p = B.perms ?? {}, row = (on, t, sub, what) => h('div', { class: 'row' }, h('span', { class: 't' }, t, h('span', { class: 'sub' }, sub)), on ? h('span', { style: 'color:#9AD9C2' }, icon('check', 26, 2.6)) : h('button', { class: 'k s', style: 'height:38px;margin-bottom:4px;padding:0 16px;flex:none', onclick: () => call('dock', { what, x: 0, y: 0 }) }, 'Mở'));
  return [row(p.mic, 'Micro', 'Để nghe bạn nói.', 'mic'), row(p.access, 'Trợ năng', 'Để hiện nút khi bàn phím mở và viết chữ vào ô. Nếu bị chặn: mở Thông tin ứng dụng, bấm dấu ba chấm, chọn Cho phép cài đặt bị hạn chế.', 'access')];
}

const SAMPLE = ['ờ thì mai mình họp lúc 2 giờ à không 3 giờ nhé ừm nhớ mang cái file báo cáo', 'Thì mai mình họp lúc 3 giờ nhé, nhớ mang cái file báo cáo.', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.', 'Mai họp 3 giờ,\nmang báo cáo.'];
const TONES = { casual: ['Thân mật', 'mai họp 3h nha, nhớ mang báo cáo'], normal: ['Bình thường', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.'], formal: ['Lịch sự', 'Ngày mai chúng ta họp lúc 3 giờ, anh chị vui lòng mang theo báo cáo.'], raw: ['Nguyên văn', 'mai mình họp lúc 3 giờ nhé nhớ mang cái file báo cáo'] };

async function turnOn() {
  if (!B.key) { page = { name: 'write', tab: 'ai' }; await draw(); document.getElementById('key')?.focus(); toast('Thêm khóa OpenRouter trước đã.'); return false; }
  const patch = { ai: true, level: Math.max(2, S.level) };
  if (!S.model) {
    try { models ??= await call('ai_models'); } catch (e) { fail(e); return false; }
    const m = order('value')[0];
    Object.assign(patch, { model: m.id, think_off: m.think_off });
  }
  return set(patch);
}
const order = by => [...models].sort((a, b) => by === 'cheap' ? a.per_1000 - b.per_1000 : by === 'smart' ? (b.score ?? -1) - (a.score ?? -1) : b.value - a.value);
/** Real sums are often far below a cent. */
const money = n => !n ? '$0' : n < 0.00001 ? '<$0,00001' : '$' + (n < 0.01 ? n.toFixed(5) : n < 1 ? n.toFixed(3) : n.toFixed(2)).replace(/(\.\d\d\d*?)0+$/, '$1').replace('.', ',');
let asked = null, askedAt = 0;
/** OpenRouter's own figures, asked for at most once a minute. */
function account(now) {
  if (!asked || Date.now() - askedAt > (now ? 5e3 : 6e4)) { askedAt = Date.now(); asked = call('ai_account'); asked.catch(() => { asked = null; }); }
  return asked;
}
function costRow(from) {
  const sum = h('span', { class: 'sub' });
  quiet(account().catch(() => call('ai_bill')).then(a => { sum.textContent = `${money(a.month)} tháng này`; }));
  return h('button', { class: 'row go', onclick: () => go('cost', { from }) }, h('span', { class: 't' }, 'Chi phí AI'), sum, icon('next', 18));
}
const usd = n => '$' + (n < 0.1 ? n.toFixed(3) : n.toFixed(2)).replace('.', ',');

const writeTabs = {
  async tidy() {
    const lv = S.ai ? S.level : Math.min(S.level, 1), F = [[20, 27, 450, 84], [23, 30, 560, 94], [28, 35, 700, 104], [33, 40, 860, 106]][lv];
    const pickLv = async n => {
      if (n >= 2 && !S.ai) { again(); return toast('Mức này cần AI, chữ sẽ được gửi tới OpenRouter.', 'Bật AI', async () => { if (await turnOn()) { await set({ level: n }); again(); } }, 8000); }
      await set({ level: n }); again();
    };
    const rule = (k, t) => toggle(t, S.rules[k], v => set({ rules: { ...S.rules, [k]: v } }));
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' },
      h('div', { class: 'plate', style: 'height:160px;box-sizing:border-box;padding:16px 20px 12px;display:flex;flex-direction:column;justify-content:space-between' }, h('p', { class: 'd', 'aria-live': 'polite', style: `letter-spacing:-.02em;font-size:${F[0]}px;line-height:${F[1]}px;font-weight:${F[2]};font-stretch:${F[3]}%;white-space:pre-line;text-wrap:pretty` }, SAMPLE[lv]), h('p', { style: 'font-size:14px;line-height:18px;color:#46605A' }, ['Giữ đúng từng chữ bạn nói.', 'Bỏ từ đệm, thêm dấu câu. Chạy trên máy.', 'AI bỏ chữ thừa, giữ cách nói của bạn.', 'AI viết lại ngắn nhất có thể.'][lv])),
      h('label', { class: 'rec', style: 'display:block;margin-top:20px;height:58px;border-radius:18px;box-sizing:border-box;padding:5px 8px 9px' }, h('span', { class: 'vh' }, 'Mức làm gọn'), h('input', { type: 'range', class: 'fd', min: 0, max: 3, step: 1, value: lv, onchange: e => pickLv(+e.target.value) })),
      h('div', { style: 'display:flex;justify-content:space-between;padding:0 8px' }, ['Không', 'Nhẹ', 'Vừa', 'Mạnh'].map((t, i) => h('button', { style: `width:62px;height:38px;padding:0;border:0;background:none;font:inherit;font-size:15px;cursor:pointer;color:${i === lv ? '#F3F6EC' : '#A8CDBE'};font-weight:${i === lv ? 750 : 500}`, 'aria-pressed': String(i === lv), onclick: () => pickLv(i) }, t))),
      rule('fix_self', 'Hiểu khi bạn tự sửa lời'), rule('fillers', 'Bỏ từ đệm: ờ, ừm, kiểu như'), rule('lists', 'Tự xuống dòng khi liệt kê'))];
  },
  async tone() {
    const { items } = await call('history', { q: '', skip: 0, n: 200 }), apps = [...new Set([...Object.keys(S.tones).filter(a => a !== '*'), ...items.map(i => i.app).filter(a => a && a !== 'BlitzFlow')])].slice(0, 20);
    const one = (a, name) => { const t = S.tones[a] ?? S.tones['*'] ?? 'normal'; return h('div', { style: 'border-top:1px solid var(--ln);padding:8px 0 12px' }, h('div', { style: 'display:flex;align-items:center;justify-content:space-between;gap:10px;height:46px' }, h('span', { class: 'h one', style: 'font-size:20px' }, name), choose('Giọng ở ' + name, Object.entries(TONES).map(([k, v]) => [k, v[0]]), t, async v => { await set({ tones: { ...S.tones, [a]: v } }); again(); }, true)), h('p', { class: 'sub', style: 'font-size:15px;line-height:20px;margin-top:3px' }, TONES[t][1])); };
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' }, !S.ai && h('p', { class: 'sub', style: 'margin-bottom:12px' }, 'Chưa bật AI: Thân mật chỉ bỏ dấu chấm cuối, Lịch sự giống Bình thường.'), one('*', apps.length ? 'App khác' : 'Mọi app'), apps.map(a => one(a, a)))];
  },
  async tpl() {
    if (page.edit != null) {
      const t = S.templates[page.edit] ?? { name: '', what: '' }, a = h('input', { class: 'in', value: t.name, placeholder: 'Dịch sang tiếng Nhật', style: 'height:48px' }), b = h('textarea', { class: 'in sel', value: t.what, placeholder: 'Nói rõ AI cần làm gì với đoạn chữ', style: 'height:130px;padding:12px 14px;resize:none;line-height:22px' }), keep = async l => { if (await set({ templates: l })) go('write', { tab: 'tpl' }); };
      return [h('div', { class: 'pg grow', style: 'display:flex;gap:12px;padding-top:14px;padding-bottom:8px' }, a, b, h('button', { class: 'k', style: 'height:48px;flex:none;margin-bottom:4px', onclick: () => { const n = { name: a.value.trim(), what: b.value.trim() }; if (!n.name) return a.focus(); if (!n.what) return b.focus(); const l = [...S.templates]; l.splice(page.edit, page.edit < l.length ? 1 : 0, n); keep(l); } }, 'Lưu mẫu'),
        h('div', { style: 'display:flex;gap:10px' }, h('button', { class: 'k g', style: 'height:44px;flex:1', onclick: () => go('write', { tab: 'tpl' }) }, 'Thôi'), S.templates[page.edit] && sure(h('button', { class: 'k g', style: 'height:44px;flex:1' }, icon('trash'), 'Xóa'), () => keep(S.templates.filter((_, j) => j !== page.edit)))))];
    }
    const works = B.os === 'windows';
    return [h('div', { class: 'pg grow', style: 'display:block;padding-top:14px' }, h('p', { style: 'margin-bottom:12px;font-size:16px;line-height:22px;text-wrap:pretty' }, works ? 'Bôi đen chữ ở app bất kỳ rồi bấm hai phím.' : 'Phím tắt cho mẫu hiện mới có trên Windows.'), !S.ai && h('p', { class: 'sub', style: 'margin-bottom:12px' }, 'Mẫu dùng AI. Bật ở mục AI bên cạnh.'),
      h('ul', {}, S.templates.map((t, n) => h('li', { style: 'border-top:1px solid var(--ln)' }, h('button', { style: 'width:100%;display:flex;align-items:center;gap:14px;padding:12px 0;border:0;background:none;font:inherit;color:var(--fg);text-align:left;cursor:pointer', onclick: () => go('write', { tab: 'tpl', edit: n }) }, works && n < 9 && h('span', { style: 'flex:none;display:flex;gap:6px' }, h('kbd', { class: 'k s', style: 'width:48px;height:44px;margin-bottom:4px;font-size:14px' }, 'Alt'), h('kbd', { class: 'k s d', style: 'width:42px;height:44px;margin-bottom:4px;font-size:21px;font-weight:800' }, String(n + 1))), h('span', { style: 'min-width:0' }, h('strong', { class: 'one', style: 'display:block;font-size:17px;line-height:22px;font-weight:650' }, t.name), h('span', { class: 'cl sub', style: 'margin-top:2px;font-size:14px;line-height:19px' }, t.what))))))),
      h('div', { style: 'flex:none;padding:8px 20px 6px' }, h('button', { class: 'k g', style: 'width:100%;height:46px', onclick: () => go('write', { tab: 'tpl', edit: S.templates.length }) }, icon('plus'), 'Thêm mẫu'))];
  },
  async ai() {
    const using = h('button', { class: 'using', onclick: () => list.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'center', behavior: 'smooth' }) });
    const list = h('div', { role: 'group', 'aria-label': 'Model', class: 'mlist' }), draws = () => {
      if (!models) return list.replaceChildren(h('p', { class: 'sub', style: 'padding:14px 0' }, 'Đang lấy danh sách model…'));
      list.replaceChildren(...order(sort).map(m => h('button', { class: 'mrow', 'aria-pressed': String(m.id === S.model), onclick: async () => { await set({ model: m.id, think_off: m.think_off }); draws(); } },
        h('span', { class: 'v', title: 'Điểm thông minh' }, m.score == null ? '–' : String(Math.round(m.score))), h('span', { style: 'min-width:0' }, h('span', { class: 'one', style: 'display:block;font-size:16px;line-height:21px;font-weight:600' }, m.name), h('span', { class: 'sub' }, m.id === S.model ? h('b', {}, 'Đang dùng') : m.id.split('/')[0], m.slow && ' · hay quá 4 giây')), h('span', { class: 'usd' }, m.per_1000 ? usd(m.per_1000) : 'Free'), m.id === S.model && icon('check', 22, 3))));
      const m = models.find(m => m.id === S.model);
      using.replaceChildren(h('span', { class: 'one', style: 'display:block' }, m ? ['Đang dùng ', h('b', {}, m.name)] : 'Chưa chọn model.'));
    };
    const load = async () => { try { models ??= await call('ai_models'); draws(); } catch (e) { list.replaceChildren(h('p', { class: 'sub', style: 'padding:14px 0 6px' }, String(e)), h('button', { class: 'k g s2', onclick: load }, 'Tải lại')); } };
    draws(); quiet(load());
    const key = h('input', { class: 'in', id: 'key', type: 'password', autocomplete: 'off', placeholder: B.key ? 'Đã lưu khóa. Dán khóa mới để đổi' : 'Khóa OpenRouter (sk-or-…)', 'aria-label': 'Khóa OpenRouter', style: 'height:46px', onchange: async () => { if (!key.value.trim()) return; try { B.key = await run('ai_key', { key: key.value }); key.value = ''; toast('Đã lưu khóa trên máy này.'); again(); } catch { /* told */ } } });
    const test = h('button', { class: 'k g s2', style: 'height:42px', onclick: async () => {
      test.disabled = true; test.replaceChildren('Đang thử'); const t = Date.now();
      try { toast(`${await call('ai_try', { text: 'Ờ thì mai mình họp lúc 3 giờ nhé, nhớ mang cái file báo cáo.' })} (${((Date.now() - t) / 1000).toFixed(1).replace('.', ',')} giây)`, null, null, 9000); } catch (e) { fail(e); }
      test.disabled = false; test.replaceChildren('Thử AI');
    } }, 'Thử AI');
    const sorts = h('div', {}), drawSort = () => sorts.replaceChildren(segs([['value', 'Đáng tiền'], ['cheap', 'Rẻ nhất'], ['smart', 'Giỏi nhất']], sort, v => { sort = v; drawSort(); draws(); }));
    drawSort();
    return [h('div', { class: 'pg grow', style: 'display:block;padding-bottom:16px' },
      toggle('Cho AI sửa trước khi dán', S.ai, async (v, e) => { if (v) { if (!await turnOn()) e.checked = false; else again(); } else { await set({ ai: false }); again(); } }, S.ai ? 'Chữ được gửi tới OpenRouter. Quá 4 giây thì dán bản làm trên máy.' : 'Đang tắt: nói xong dán luôn, không gửi gì ra ngoài.'),
      h('div', { style: 'height:4px' }), key, B.key && h('div', { style: 'display:flex;gap:8px;margin:14px 0 18px' }, S.ai && test, B.key && h('button', { class: 'flat', style: 'height:42px;padding:0 10px;color:var(--fg2)', onclick: async () => { await run('ai_key', { key: '' }); B.key = false; await set({ ai: false }); again(); } }, 'Xóa khóa')),
      B.key && costRow('ai'),
      h('h2', { class: 'h2', style: 'margin:22px 0 0' }, 'Model'), using, sorts, h('div', { class: 'sub', style: 'display:flex;justify-content:space-between;margin:14px 0 6px' }, h('span', {}, 'Điểm thông minh'), h('span', {}, 'Giá 1.000 câu')), list)];
  },
};

// ---- drawing ----

let leave = null, turn = 0;
async function draw(same) {
  const t = ++turn, focus = document.activeElement?.id, sel = same && focus && [document.activeElement.selectionStart, document.activeElement.selectionEnd];
  const old = leave; leave = null;
  let kids;
  try { kids = await pages[page.name](); } catch (e) { kids = [bar(() => go('home'), 'Có lỗi'), h('p', { class: 'pg sel' }, String(e?.message ?? e))]; }
  if (t !== turn) { leave?.(); leave = old; return; }
  old?.();
  const top = same ? root.querySelector('.grow')?.scrollTop : 0;
  root.replaceChildren(...kids.flat(3).filter(Boolean));
  if (toastEl && Date.now() < toastEnd) root.append(toastEl);
  if (top) { const g = root.querySelector('.grow'); if (g) g.scrollTop = top; }
  if (same && focus) { const e = document.getElementById(focus); e?.focus(); try { if (sel) e.setSelectionRange(...sel); } catch { /* not a text field */ } }
  light();
  root.dataset.page = page.name;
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
  if (glow) { glow.style.opacity = +(v.phase === 'listening'); glow.nextSibling.classList.toggle('on', v.phase === 'listening'); document.getElementById('say').classList.toggle('lit-text', v.phase === 'listening'); }
  if (page.name === 'welcome') {
    if (v.phase === 'done' || v.phase === 'loose') { page.ok = v.text; draw(); }
    if (v.phase === 'error') toast(v.text, v.mic && !mobile() ? 'Đổi micro' : null, () => go('settings'));
    return;
  }
  if (v.phase === 'error') toast(v.text, v.mic && !mobile() ? 'Đổi micro' : null, () => go('settings'));
  if (v.note) toast(`Dán bản chưa qua AI. ${v.note}`);
  if (v.phase === 'idle' || v.phase === 'done' || v.phase === 'loose') news();
});
on('live', v => { words = v; if (talk.phase === 'listening') light(); });
on('history', news);
on('meeting', () => { if (page.name === 'meet' || page.name === 'notes' && page.tab === 'meets') again(); });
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
const fit = () => {
  if (mobile() || Math.abs(innerWidth - 420) < 2 && Math.abs(innerHeight - 720) < 2 && outerHeight <= screen.availHeight + 12) { fits = 0; return; }
  if (++fits < 5) quiet(call('window', { what: 'fit', dpr: devicePixelRatio }));
};

try {
  B = await call('boot'); S = B.settings;
  fit(); window.addEventListener('resize', fit);
  up = await call('update', { what: 'state' }).catch(() => up);
  if (!S.welcomed) page = { name: 'welcome' };
  await draw();
  if (B.missing.length) toast(`Thiếu file nhận dạng: ${B.missing.join(', ')}. Cài lại BlitzFlow.`, null, null, 60000);
  watch();
} catch (e) { root.replaceChildren(h('p', { class: 'pg', style: 'padding-top:60px' }, `Không mở được BlitzFlow: ${e?.message ?? e}`)); }
