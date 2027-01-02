// Stands in for the Rust side so that the pages can be tested in a plain browser.
(() => {
  const params = new URLSearchParams(location.search), ui = params.get('ui') ?? 'en', tr = (en, vi) => ui === 'vi' ? vi : en;
  const now = Date.now(), min = 6e4, L = {}, log = [];
  const w = t => t.split(' ').map((t, i) => ({ t, s: i / 3, e: i / 3 + .3, v: Math.abs(Math.sin(i * 1.7)) }));
  const texts = [['Slack', tr('Let’s meet at 3 tomorrow, and bring the report so that everyone can read it before we decide.', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo để cả nhóm xem trước khi chốt.')], ['Visual Studio Code', tr('Fix the audio reader so that it keeps the last word, then run the tests on Windows again.', 'Sửa hàm đọc audio để không mất chữ cuối câu, rồi chạy lại test trên Windows.')], ['', tr('Shopping list:\n1. milk\n2. eggs\n3. bread', 'Danh sách mua đồ:\n1. sữa\n2. trứng\n3. bánh mì'), { loose: true }], ['Gmail', '', { waiting: true }], ['Gmail', tr('Here is the final draft. Could you look at the prices on page three?', 'Em gửi anh bản cuối, anh xem giúp em phần giá ở trang ba với nhé.'), { ai: true }], [tr('WhatsApp', 'Zalo'), tr('What’s for dinner', 'Tối nay ăn gì'), {}]];
  let hist = params.has('empty') ? [] : Array.from({ length: 90 }, (_, n) => { const [app, text, x] = texts[n % 6]; return { id: now - n * (n < 6 ? 9 : 200) * min, app, text, secs: 6.4, ai: false, loose: false, waiting: false, audio: true, ...x }; });
  const ROUTER = 'https://openrouter.ai/api/v1';
  const settings = { ui, lang: 'auto', langs: params.has('first') ? ['en'] : tr(['en', 'es'], ['vi', 'en']), mic: '', binds: { hold: ['CapsLock'], hands_free: ['Ctrl', 'Win', 'Space'], command: ['Ctrl', 'Win', 'Alt'], paste_last: ['Alt', 'Shift', 'Z'] }, dock: { screen: '', edge: 'bottom', at: .5 }, show_dock: true, rules: { fix_self: true, fillers: true, lists: true }, level: 1, ai: false, ai_from: 'api', api: ROUTER, claude: '', codex: '', meet_online: true, model: '', think_off: false, cloud: params.has('cloud'), stt: { model: params.has('cloud') ? 'd/ear' : '', terms: 0, times: false }, no_local: params.has('gone'), tones: { Slack: 'casual' }, templates: tr([{ name: 'Polish the text', what: 'Fix grammar and make it read well. Keep the meaning.' }, { name: 'Turn into a prompt', what: 'Turn loose thoughts into a clear request for an AI.' }], [{ name: 'Trau chuốt', what: 'Sửa câu cho gọn và đúng, giữ nguyên ý.' }, { name: 'Thành prompt', what: 'Biến ý nói lộn xộn thành yêu cầu rõ ràng cho AI.' }]), autostart: false, auto_update: true, audio_days: 7, text_days: 0, welcomed: !params.has('first') };
  const data = { dict: tr([{ from: 'get hub', to: 'GitHub' }, { from: 'cooper netties', to: 'Kubernetes' }, { from: '', to: 'Alexandria Featherstonehaugh' }], [{ from: 'đíp loi', to: 'deploy' }, { from: 'ghít hắp', to: 'GitHub' }, { from: '', to: 'Nguyễn Hoàng Phương Uyên' }]), snips: [tr({ from: 'my address', to: '12 Example Street, Sample Town, AB1 2CD' }, { from: 'địa chỉ nhà', to: 'Số 12 ngõ 34 phố Ví Dụ, phường Mẫu, Hà Nội' })], notes: [{ id: now - 40 * min, text: tr('Ask again about the price of the team shirts, and settle it before Friday.', 'Hỏi lại báo giá in áo cho cả đội, chốt trước thứ sáu.') }] };
  const wave = k => Array.from({ length: 36 }, (_, i) => Math.max(0, Math.sin(i * .52 + k)) * 40);
  const meetings = [{ id: new Date(now).setHours(9, 30, 0, 0) - 864e5, title: '', secs: 2700, lines: [{ me: false, at: 12, text: tr('Sync worries me most. Done properly, it won’t be ready by January.', 'Mình lo nhất là phần đồng bộ, làm kỹ thì không kịp tháng Một.') }, { me: true, at: 31, text: tr('Then let’s leave sync out of the first version and keep everything on the device.', 'Vậy bỏ đồng bộ khỏi bản đầu, chỉ lưu trong máy thôi.') }], me: wave(.4), them: wave(3.5), summary: tr('The test version comes out on January 15, without sync, to make the date.', 'Ra bản thử ngày 15/1, bỏ đồng bộ để kịp hạn.'), todos: [{ text: tr('Send the design to everyone', 'Gửi bản thiết kế cho cả nhóm'), who: 'me', done: true }, { text: tr('List the people who will test it', 'Lập danh sách người dùng thử'), who: 'them', done: false }], busy: false, audio: true, error: '' }];
  let rec = null, writing = {}, steps = [], busy = {}, keys = params.has('cloud') ? [ROUTER] : [], plays = 0, sounds = 0;
  meetings.push({ ...meetings[0], id: meetings[0].id - 864e5 + 5 * 36e5, title: '', room: true, secs: 610, them: wave(0).map(() => 0), summary: '', todos: [] });
  const model = (id, name, per_1000, score, value, slow = false) => ({ id, name, input: 1, output: 2, per_1000, score, slow, think_off: slow, value });
  const models = [model('a/flash', 'Flash Lite', .06, 32, 90), model('b/nano', 'Nano', .02, 14, 60), model('c/big', 'Model With A Very Long Name To Test Cutting Thinking', 1.4, 58, 40, true)];
  const voice = (id, name, hour, made, best = false) => ({ id, name, hour, made, terms: best ? 1000 : 0, times: best, best });
  const voices = [voice('d/ear', 'Ear Mini', null, 3), voice('e/scribe', 'Scribe With A Very Long Name To Test Cutting', .2, 9), voice('f/transcribe', 'Transcribe 2.5', .1, 5, true), voice('g/open', 'Open Ear', 0, 1)];
  const emit = (n, v) => (L[n] ?? []).forEach(f => f({ payload: v }));
  const bring = () => {
      const id = Date.now(), m = { id, title: tr('Lecture 4, sound and hearing', 'Bài giảng 4, âm thanh và thính giác'), secs: 0, room: true, file: true, lines: [], me: wave(0).map(() => 0), them: wave(0).map(() => 0), summary: '', todos: [], busy: true, error: '' };
      meetings.unshift(m);
      const pct = n => { writing[id] = n; emit('wrote', [id, n]); };
      // the test says when it goes on, so that a slow computer sees every step
      steps = [() => { m.secs = 1840; pct(0); emit('meeting', id); pct(42); }, () => { delete writing[id]; Object.assign(m, { busy: false, me: wave(1), lines: [{ me: true, at: 0, text: tr('Good morning, everyone. Today we talk about how the ear works.', 'Chào cả lớp. Hôm nay ta nói về cách tai hoạt động.') }, { me: true, at: 22, text: tr('Let’s start with the outer ear.', 'Bắt đầu từ tai ngoài.') }] }); emit('meeting', id); }];
    return [id];
  };
  // a file that was there before the page: shared by another app
  const early = () => params.get('shared') === 'bad' ? [['oops', 'a.m4a: ?']] : [['brought', bring()]];
  const f = {
    boot: () => ({ settings: structuredClone(settings), keys, ...structuredClone(data), today: 1240, os: params.get('os') ?? 'windows', version: '0.2.0', missing: [], early: params.has('shared') ? early() : null, perms: { mic: false, access: false } }),
    set: ({ patch }) => {
      if (patch.api && patch.api !== settings.api) { if (!patch.api.startsWith('http')) throw tr('Enter the full address of the service.', 'Nhập đủ địa chỉ của dịch vụ.'); patch = { ...patch, model: '', think_off: false }; }
      return structuredClone(Object.assign(settings, patch));
    },
    put: ({ what, list }) => { data[what] = list; },
    history: ({ q, skip, n }) => ({ items: hist.filter(i => (i.text + i.app).toLowerCase().includes(q.toLowerCase())).slice(skip, skip + n), today: hist.length ? 1240 : 0 }),
    item: ({ id }) => { const i = hist.find(i => i.id === id); return { ...i, words: i.waiting ? [] : w(tr('um so ', 'ờ thì ') + i.text), lang: tr('en', 'vi'), bars: Array.from({ length: 30 }, (_, i) => Math.abs(Math.sin(i))) }; },
    copy: ({ id }) => { const i = hist.find(i => i.id === id); if (i) i.loose = false; }, paste() {}, undo() {}, retry() { throw tr('Still couldn’t make it out. Try again closer to the microphone.', 'Vẫn chưa nghe ra. Thử nói lại gần micro hơn.'); },
    remove: ({ id }) => { hist = hist.filter(i => i.id !== id); }, edit: ({ id, text }) => { hist.find(i => i.id === id).text = text; return tr({ from: 'report', to: 'summary' }, { from: 'báo cáo', to: 'report' }); },
    talk: ({ what }) => {
      if (what === 'start' || what === 'free') { emit('state', { phase: 'listening', free: what === 'free', app: 'BlitzFlow' }); emit('live', w(tr('it’s a lovely day let’s get some coffee', 'hôm nay trời đẹp quá mình đi cà phê nhé'))); }
      if (what === 'cancel') emit('state', { phase: 'idle' });
      if (what === 'stop') { emit('state', { phase: 'writing' }); const text = tr('It’s a lovely day, let’s get some coffee.', 'Hôm nay trời đẹp, mình đi cà phê nhé.'); hist.unshift({ id: Date.now(), app: 'BlitzFlow', text, secs: 3, audio: true }); setTimeout(() => { emit('insert', text); emit('state', { phase: 'done', text, words: 9, own: true }); }, 50); }
    },
    langs: ({ what, code }) => {
      const st = (x = {}) => ({ all: 'en es it pt vi ru uk zh ja ko ku-Kurmanji'.split(' ').map(c => ({ code: c, size: 'en es it pt'.includes(c) || settings.langs.includes(c) ? 0 : 36794068, on: settings.langs.includes(c) })), loading: '', pct: 0, error: '', local: settings.no_local ? 0 : 81e6, back: 755e5, ...busy, ...x });
      const turn = x => emit('settings', structuredClone(Object.assign(settings, x)));
      if (what === 'forget') turn({ no_local: true });
      if (what === 'restore') { busy = { loading: '*' }; setTimeout(() => { busy.pct = 42; emit('langs', st()); }, 30); setTimeout(() => { busy = {}; turn({ cloud: false, no_local: false }); emit('langs', st()); }, 700); }
      if (what === 'drop') { settings.langs = settings.langs.filter(c => c !== code); emit('settings', structuredClone(settings)); }
      if (what === 'add') {
        const done = () => { settings.langs.push(code); emit('settings', structuredClone(settings)); };
        if ('en es it pt'.includes(code)) done(); else { setTimeout(() => emit('langs', st({ loading: code, pct: 42 })), 30); setTimeout(() => { if (code === 'ko') return emit('langs', st({ error: tr('Could not download it. Check your connection.', 'Không tải được. Xem lại mạng.') })); done(); emit('langs', st()); }, 700); return st({ loading: code }); }
      }
      return st();
    },
    update: ({ what }) => { const v = { phase: 'idle', pct: 0, text: '', version: null, installs: (params.get('os') ?? 'windows') === 'windows', checked: 0 }; if (what === 'check') setTimeout(() => emit('update', { ...v, phase: 'found', version: '0.3.0' })); if (what === 'go') setTimeout(() => emit('update', { ...v, phase: 'loading', pct: 42, version: '0.3.0' })); return v; },
    watch() {}, mics: () => tr(['Laptop microphone', 'Headset'], ['Micro laptop', 'Tai nghe']), ask_keys: () => ['F9'], ai_key: ({ key, api = settings.api }) => { if (!key && api === ROUTER && settings.cloud) emit('settings', structuredClone(Object.assign(settings, { cloud: false }))); return keys = [...keys.filter(k => k !== api), ...key ? [api] : []]; },
    speech_models: () => { if (params.has('offline')) throw tr('Could not get the list of models. Check your connection.', 'Không tải được danh sách model. Kiểm tra mạng.'); return voices; },
    ai_models: () => settings.api === ROUTER ? models : ['gpt-nano', 'gpt-large'].map(id => ({ id, name: id, per_1000: 0, score: null, value: 0, think_off: false, slow: false })),
    ai_plan: ({ who }) => { if (who === 'codex') throw tr('Codex was not found on this computer. Install it, sign in, then look again.', 'Không thấy Codex trên máy này. Cài và đăng nhập rồi tìm lại.'); return { models: [['haiku', 'Haiku'], ['sonnet', 'Sonnet'], ['opus', 'Opus']], now: settings.claude || 'haiku' }; },
    // what was playing says that it ended, a moment after the next one began
    play: ({ id, from }) => {
      const was = sounds, n = sounds = id == null ? 0 : ++plays;
      if (was) setTimeout(() => emit('play', { n: was, at: null }), 20);
      const all = from == null ? [[1.3, 100], [3.8, 300], [null, 1500]] : [[from + .1, 100], [from + 2, 300], ...(from > 2600 ? [[null, 500]] : [])];
      if (n) all.forEach(([at, ms]) => setTimeout(() => { if (n !== sounds) return; if (at == null) sounds = 0; emit('play', { n, at }); }, ms));
      return n;
    },
    ai_account: () => { if (params.has('offline')) throw tr('Could not reach OpenRouter.', 'Không kết nối được OpenRouter.'); return { today: .0021, month: .0384, total: 1.27, left: 4.73 }; },
    ai_bill: () => ({ today: .00009, month: .0312, total: .0312, models: params.has('empty') ? [] : [['a/flash', { calls: 412, usd: .0305 }], ['gone/old-model', { calls: 3, usd: .0007 }]] }), ai_try: () => tr('Let’s meet at 3 tomorrow. Remember to bring the report.', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo.'),
    stats: () => ({ total: 15720, days: Array.from({ length: 30 }, (_, i) => [new Date(now - (29 - i) * 864e5).toISOString().slice(0, 10), [180, 0, 420, 700, 1200][i % 5]]), per_minute: 148, streak: 14, apps: [['Slack', 41], ['Visual Studio Code', 27], ['Gmail', 18], [tr('Other', 'Khác'), 14]] }),
    bring: () => emit('brought', bring()),
    meetings: () => ({ rec, writing, sorting: window.__sorting ?? [], list: structuredClone(meetings) }), meet: ({ what, id }) => { if (what === 'who') { const m = meetings.find(m => m.id === id), t = tr(['Good morning, doctor, how are my results?', 'Your blood count is fine, and so is your sugar.', 'Is there anything I should do?', 'Drink more water and eat less fat.'], ['Chào bác sĩ, kết quả của tôi thế nào?', 'Công thức máu tốt, đường máu cũng bình thường.', 'Tôi có cần làm gì không?', 'Anh uống nhiều nước và ăn ít dầu mỡ.']); m.names = tr(['Patient', 'Doctor'], ['Bệnh nhân', 'Bác sĩ']); m.lines = t.map((text, i) => ({ me: true, at: i * 6, text, by: i % 2 + 1 })); emit('meeting', id); } if (what === 'delete') meetings.splice(meetings.findIndex(m => m.id === id), 1); if (what === 'start') rec = { secs: 0, alone: null, room: !settings.meet_online, id: 1 }; if (what === 'stop') rec = null; return what === 'ask' ? tr('January 15.', 'Ngày 15/1.') : ''; }, window() {}, dock() {}, hand() {},
    fix: ({ id, todos, names, line }) => { const m = meetings.find(m => m.id === id); if (todos) m.todos = structuredClone(todos); if (names) m.names = [...names]; if (line) m.lines[line[0]].by = line[1]; emit('meeting', id); },
  };
  window.__log = log; window.__emit = emit; window.__step = () => steps.shift()();
  window.__TAURI__ = { core: { invoke: async (n, a) => { log.push([n, structuredClone(a)]); return f[n](a); } }, event: { listen: async (n, g) => { (L[n] ??= []).push(g); return () => {}; } } };
})();
