// Stands in for the Rust side so that the pages can be tested in a plain browser.
(() => {
  const now = Date.now(), min = 6e4, L = {}, log = [];
  const w = t => t.split(' ').map((t, i) => ({ t, s: i / 3, e: i / 3 + .3, v: Math.abs(Math.sin(i * 1.7)) }));
  const texts = [['Slack', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo để cả nhóm xem trước khi chốt.'], ['Visual Studio Code', 'Sửa hàm đọc audio để không mất chữ cuối câu, rồi chạy lại test trên Windows.'], ['', 'Danh sách mua đồ:\n1. sữa\n2. trứng\n3. bánh mì', { loose: true }], ['Gmail', '', { failed: true }], ['Gmail', 'Em gửi anh bản cuối, anh xem giúp em phần giá ở trang ba với nhé.', { ai: true }], ['Zalo', 'Tối nay ăn gì', {}]];
  const params = new URLSearchParams(location.search);
  let hist = params.has('empty') ? [] : Array.from({ length: 90 }, (_, n) => { const [app, text, x] = texts[n % 6]; return { id: now - n * (n < 6 ? 9 : 200) * min, app, text, secs: 6.4, ai: false, loose: false, failed: false, audio: true, ...x }; });
  const settings = { lang: 'auto', langs: params.has('first') ? ['en'] : ['vi', 'en'], mic: '', binds: { hold: ['CapsLock'], hands_free: ['Ctrl', 'Win', 'Space'], command: ['Ctrl', 'Win', 'Alt'], paste_last: ['Alt', 'Shift', 'Z'] }, dock: { screen: '', edge: 'bottom', at: .5 }, show_dock: true, rules: { fix_self: true, fillers: true, lists: true }, level: 1, ai: false, model: '', think_off: false, tones: { Slack: 'casual' }, templates: [{ name: 'Trau chuốt', what: 'Sửa câu cho gọn và đúng, giữ nguyên ý.' }, { name: 'Thành prompt', what: 'Biến ý nói lộn xộn thành yêu cầu rõ ràng cho AI.' }], autostart: false, auto_update: true, audio_days: 7, text_days: 0, welcomed: !params.has('first') };
  const data = { dict: [{ from: 'đíp loi', to: 'deploy' }, { from: 'ghít hắp', to: 'GitHub' }, { from: '', to: 'Nguyễn Hoàng Phương Uyên' }], snips: [{ from: 'địa chỉ nhà', to: 'Số 12 ngõ 34 phố Ví Dụ, phường Mẫu, Hà Nội' }], notes: [{ id: now - 40 * min, text: 'Hỏi lại báo giá in áo cho cả đội, chốt trước thứ sáu.' }] };
  const wave = k => Array.from({ length: 36 }, (_, i) => Math.max(0, Math.sin(i * .52 + k)) * 40);
  const meetings = [{ id: now - 90 * min, title: 'Cuộc họp sáng', secs: 2700, lines: [{ me: false, at: 12, text: 'Mình lo nhất là phần đồng bộ, làm kỹ thì không kịp tháng Một.' }, { me: true, at: 31, text: 'Vậy bỏ đồng bộ khỏi bản đầu, chỉ lưu trong máy thôi.' }], me: wave(.4), them: wave(3.5), summary: 'Ra bản thử ngày 15/1, bỏ đồng bộ để kịp hạn.', todos: [{ text: 'Gửi bản thiết kế cho cả nhóm', who: 'Bạn', done: true }, { text: 'Lập danh sách người dùng thử', who: 'Bên kia', done: false }], busy: false, error: '' }];
  let rec = null, key = false;
  const model = (id, name, per_1000, score, value, slow = false) => ({ id, name, input: 1, output: 2, per_1000, score, slow, think_off: slow, value });
  const models = [model('a/flash', 'Flash Lite', .06, 32, 90), model('b/nano', 'Nano', .02, 14, 60), model('c/big', 'Model Rất Dài Tên Để Thử Cắt Chữ Thinking', 1.4, 58, 40, true)];
  const emit = (n, v) => (L[n] ?? []).forEach(f => f({ payload: v }));
  const f = {
    boot: () => ({ settings: structuredClone(settings), key, ...structuredClone(data), today: 1240, os: params.get('os') ?? 'windows', version: '0.1.4', missing: [], perms: { mic: false, access: false } }),
    set: ({ patch }) => structuredClone(Object.assign(settings, patch)),
    put: ({ what, list }) => { data[what] = list; },
    history: ({ q, skip, n }) => ({ items: hist.filter(i => (i.text + i.app).toLowerCase().includes(q.toLowerCase())).slice(skip, skip + n), today: hist.length ? 1240 : 0 }),
    item: ({ id }) => { const i = hist.find(i => i.id === id); return { ...i, words: i.failed ? [] : w('ờ thì ' + i.text), lang: 'vi', bars: Array.from({ length: 30 }, (_, i) => Math.abs(Math.sin(i))) }; },
    audio: () => new ArrayBuffer(44), copy: ({ id }) => { const i = hist.find(i => i.id === id); if (i) i.loose = false; }, paste() {}, undo() {}, retry() { throw 'Vẫn chưa nghe ra. Thử nói lại gần micro hơn.'; },
    remove: ({ id }) => { hist = hist.filter(i => i.id !== id); }, edit: ({ id, text }) => { hist.find(i => i.id === id).text = text; return { from: 'báo cáo', to: 'report' }; },
    talk: ({ what }) => {
      if (what === 'start' || what === 'free') { emit('state', { phase: 'listening', free: what === 'free', app: 'BlitzFlow' }); emit('live', w('hôm nay trời đẹp quá mình đi cà phê nhé')); }
      if (what === 'cancel') emit('state', { phase: 'idle' });
      if (what === 'stop') { emit('state', { phase: 'writing' }); const text = 'Hôm nay trời đẹp, mình đi cà phê nhé.'; hist.unshift({ id: Date.now(), app: 'BlitzFlow', text, secs: 3, audio: true }); setTimeout(() => { emit('insert', text); emit('state', { phase: 'done', text, words: 9, own: true }); }, 50); }
    },
    langs: ({ what, code }) => {
      const st = (x = {}) => ({ all: 'en es it pt vi ru uk zh ja ko ku-Kurmanji'.split(' ').map(c => ({ code: c, size: 'en es it pt'.includes(c) || settings.langs.includes(c) ? 0 : 36794068, on: settings.langs.includes(c) })), loading: '', pct: 0, error: '', ...x });
      if (what === 'drop') { settings.langs = settings.langs.filter(c => c !== code); emit('settings', structuredClone(settings)); }
      if (what === 'add') {
        const done = () => { settings.langs.push(code); emit('settings', structuredClone(settings)); };
        if ('en es it pt'.includes(code)) done(); else { setTimeout(() => emit('langs', st({ loading: code, pct: 42 })), 30); setTimeout(() => { if (code === 'ko') return emit('langs', st({ error: 'Không tải được. Xem lại mạng.' })); done(); emit('langs', st()); }, 700); return st({ loading: code }); }
      }
      return st();
    },
    update: ({ what }) => { const v = { phase: 'idle', pct: 0, text: '', version: null, installs: (params.get('os') ?? 'windows') === 'windows', checked: 0 }; if (what === 'check') setTimeout(() => emit('update', { ...v, phase: 'found', version: '0.2.0' })); if (what === 'go') setTimeout(() => emit('update', { ...v, phase: 'loading', pct: 42, version: '0.2.0' })); return v; },
    watch() {}, mics: () => ['Micro laptop', 'Tai nghe'], ask_keys: () => ['F9'], ai_key: ({ key: k }) => (key = !!k), ai_models: () => models, ai_account: () => { if (params.has('offline')) throw 'Không kết nối được OpenRouter.'; return { today: .0021, month: .0384, total: 1.27, left: 4.73 }; },
    ai_bill: () => ({ today: .00009, month: .0312, total: .0312, models: params.has('empty') ? [] : [['a/flash', { calls: 412, usd: .0305 }], ['gone/model-cu', { calls: 3, usd: .0007 }]] }), ai_try: () => 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.',
    stats: () => ({ total: 15720, days: Array.from({ length: 30 }, (_, i) => [new Date(now - (29 - i) * 864e5).toISOString().slice(0, 10), [180, 0, 420, 700, 1200][i % 5]]), per_minute: 148, streak: 14, apps: [['Slack', 41], ['Visual Studio Code', 27], ['Gmail', 18], ['Khác', 14]] }),
    meetings: () => ({ rec, list: meetings }), meet: ({ what }) => { if (what === 'start') rec = { secs: 0, alone: null, id: 1 }; if (what === 'stop') rec = null; return what === 'ask' ? 'Ngày 15/1.' : ''; }, window() {}, dock() {},
  };
  window.__log = log; window.__emit = emit;
  window.__TAURI__ = { core: { invoke: async (n, a) => { log.push([n, structuredClone(a)]); return f[n](a); } }, event: { listen: async (n, g) => { (L[n] ??= []).push(g); return () => {}; } } };
})();
