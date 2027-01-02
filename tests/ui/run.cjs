// node tests/ui/run.cjs [folder for screenshots]   ONLY=dock runs the tests with that in their name
const { chromium } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path'), assert = require('assert'), { AsyncLocalStorage } = require('async_hooks');
const ui = path.join(__dirname, '../../ui'), shots = process.argv[2], types = { js: 'text/javascript', css: 'text/css', html: 'text/html', woff2: 'font/woff2' };
const srv = http.createServer((q, r) => { const p = path.join(ui, q.url.split('?')[0]); if (!fs.existsSync(p) || !p.startsWith(ui)) { r.writeHead(404); return r.end(); } r.writeHead(200, { 'content-type': types[p.split('.').pop()] ?? '' }); fs.createReadStream(p).pipe(r); });
(async () => {
  await new Promise(r => srv.listen(0, r));
  const url = `http://localhost:${srv.address().port}/`, b = await chromium.launch({ channel: process.env.CHANNEL }), errors = [];
  // letters only Vietnamese uses: none may be left on an English screen
  const LETTERS = /[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]/i;
  // most tests run side by side; those that look at single frames get the computer for themselves
  const here = new AsyncLocalStorage(), many = [], alone = [];
  const work = async list => { while (list.length) await list.shift()(); };
  const suite = async ui => {
  const L = (en, vi) => ui === 'vi' ? vi : en;
  const open = async (file = 'index.html', size = { width: +(process.env.W ?? 420), height: +(process.env.H ?? 720) }, reducedMotion = 'reduce') => {
    const p = await b.newPage({ viewport: size, screen: { width: 1920, height: 1080 }, reducedMotion });
    p.setDefaultTimeout(6000);
    p.on('pageerror', e => errors.push(String(e)));
    p.on('console', m => m.type() === 'error' && !m.text().includes('404') && errors.push(m.text()));
    await p.addInitScript({ path: path.join(__dirname, 'mock.js') });
    await p.goto(`${url}${file}${file.includes('?') ? '&' : '?'}ui=${ui}`); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(120);
    let n = 0;
    p.shot = async name => {
      await p.waitForTimeout(60);
      if (shots) await p.screenshot({ path: `${shots}/${ui}-${String(here.getStore()).padStart(2, '0')}${String.fromCharCode(97 + n++)}-${name}.png`, omitBackground: true });
      // nothing may stick out sideways or be cut off without an ellipsis
      const bad = await p.evaluate(() => [...document.querySelectorAll('button,span,p,h1,h2,strong,dd,dt')].filter(e => {
        const r = e.getBoundingClientRect(); if (!r.width || !e.textContent.trim() || e.closest('.vh,.words,.flood')) return false;
        return r.right > innerWidth + 1 || r.left < -4 || (e.matches('button') && e.scrollWidth > e.clientWidth + 1 && !e.querySelector('.one,.cl')) || (e.matches('.cap > .d') && e.scrollWidth > e.clientWidth + 1);
      }).map(e => e.textContent.trim().slice(0, 40)));
      assert.deepEqual(bad, [], `${name}: does not fit`);
      assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll('.grow,body')].filter(e => e.scrollWidth > e.clientWidth && e.clientWidth).map(e => e.className)), [], `${name}: can be moved sideways`);
      if (ui === 'en') {
        const seen = await p.evaluate(() => [...document.querySelectorAll('body, body *')].flatMap(e => [...['aria-label', 'title', 'placeholder'].map(a => e.getAttribute(a)), e.value, ...[...e.childNodes].filter(c => c.nodeType === 3).map(c => c.data)]).filter(t => typeof t === 'string'));
        assert.deepEqual(seen.filter(t => LETTERS.test(t.replace('Tiếng Việt', ''))), [], `${name}: Vietnamese on an English screen`);
      }
    };
    p.calls = name => p.evaluate(n => window.__log.filter(l => l[0] === n).map(l => l[1]), name);
    return p;
  };
  const add = (list, name, f) => { const no = ++count; if (name.includes(process.env.ONLY ?? '')) list.push(() => here.run(no, async () => { try { await f(); console.log(`ok   ${ui} ${name}`); } catch (e) { console.log(`FAIL ${ui} ${name}` + '\n     ' + String(e.message).slice(0, 700)); process.exitCode = 1; } })); };
  let count = 0;
  const test = (name, f) => add(many, name, f), timed = (name, f) => add(alone, name, f);

  // the small screen of the introduction: the button comes out, talks, takes its text back, moves to another edge
  const practise = async p => {
    const r = await p.locator('.scr').boundingBox(), calls = (await p.calls('talk')).length, out = () => p.locator('.edge').evaluate(e => e.classList.contains('out')), did = () => p.locator('.how .did').count();
    await p.waitForTimeout(250); await p.shot('welcome-edge'); assert.deepEqual([await out(), await did()], [false, 0]);
    await p.mouse.move(r.x + r.width / 2, r.y + 60); await p.mouse.move(r.x + r.width / 2, r.y + r.height - 14, { steps: 5 }); await p.waitForTimeout(250); assert.deepEqual([await out(), await did()], [true, 1]); await p.shot('welcome-edge-out');
    await p.locator('.edge .idle').click(); await p.waitForTimeout(900); await p.shot('welcome-edge-on'); await p.locator('.edge .sq').click(); await p.waitForTimeout(200); await p.shot('welcome-edge-writing');
    await p.locator('.edge').getByText(L('4 words', '5 từ')).waitFor(); assert.equal(await did(), 2); await p.shot('welcome-edge-done');
    await p.locator('.edge').getByText(L('Undo', 'Hoàn tác')).click(); assert.equal((await p.locator('.scr .type').textContent()).trim(), '');
    await p.mouse.move(r.x + r.width / 2, r.y + r.height - 20); await p.waitForTimeout(250); const b = await p.locator('.edge .idle').boundingBox(); await p.mouse.move(b.x + 20, b.y + 12); await p.mouse.down(); await p.mouse.move(r.x + r.width - 30, r.y + 120, { steps: 6 }); await p.shot('welcome-edge-held'); await p.mouse.up(); await p.waitForTimeout(250);
    assert.equal(await p.locator('.edge').getAttribute('data-at'), 'right'); assert.equal(await did(), 3); await p.shot('welcome-edge-moved');
    assert.equal((await p.calls('talk')).length, calls); // nothing was recorded
  };

  await test('home: history rows, copy, talk', async () => {
    const p = await open(); await p.shot('home');
    const full = await p.locator('.it').evaluateAll(l => { const b = l[0].parentElement.getBoundingClientRect(); return l.filter(e => e.getBoundingClientRect().bottom <= b.bottom).length; });
    assert(full >= 4, `only ${full} rows visible`);
    await p.getByRole('button', { name: L('Copy', 'Sao chép') }).first().click();
    assert((await p.calls('copy'))[0].text.startsWith(L('Let’s meet', 'Mai mình họp')));
    const k = await p.locator('#talk button').boundingBox();
    await p.mouse.move(k.x + 80, k.y + 40); await p.mouse.down(); await p.waitForTimeout(550); await p.shot('listening');
    assert.equal(await p.locator('#legend').textContent(), L('Let go to finish', 'Thả để xong'));
    await p.mouse.up(); await p.waitForTimeout(300);
    assert.deepEqual((await p.calls('talk')).map(x => x.what), ['start', 'stop']);
    assert((await p.locator('.it').first().textContent()).includes(L('It’s a lovely day', 'Hôm nay trời đẹp')));
    // hands free, then one press ends it
    await p.mouse.down(); await p.waitForTimeout(500); await p.evaluate(() => window.__emit('state', { phase: 'listening', free: true })); await p.mouse.up();
    assert.equal(await p.locator('#legend').textContent(), L('Press to finish', 'Bấm để xong'));
    await p.mouse.down(); await p.mouse.up();
    assert.deepEqual((await p.calls('talk')).map(x => x.what), ['start', 'stop', 'start', 'stop']);
    await p.close();
  });
  await test('home: empty, and the error message', async () => {
    const p = await open('index.html?empty'); await p.shot('home-empty');
    await p.evaluate(() => window.__emit('state', { phase: 'error', text: document.documentElement.lang === 'vi' ? 'Không nghe thấy tiếng.' : 'No sound was heard.', mic: true }));
    await p.getByRole('button', { name: L('Change mic', 'Đổi micro') }).click(); await p.getByText(L('Keep recordings', 'Giữ bản ghi âm')).waitFor(); await p.close();
  });
  await test('home: a language that finished loading shows up', async () => {
    const p = await open('index.html?first&os=android'); await p.evaluate(() => window.__TAURI__.core.invoke('set', { patch: { welcomed: true } })); await p.getByRole('button', { name: L('English, included', 'Tiếng Anh, có sẵn') }).click(); await p.getByText(L('Later', 'Để sau')).click(); await p.getByRole('button', { name: L('Start using it', 'Bắt đầu dùng') }).click(); await p.locator('.pick').getByText(L('English', 'Tiếng Anh')).waitFor();
    await p.evaluate(() => window.__TAURI__.core.invoke('langs', { what: 'add', code: 'vi' })); await p.locator('.pick').getByText(L('English, Vietnamese', 'Anh, Việt')).waitFor(); await p.close();
  });
  await test('home: a recording that is not text yet', async () => {
    const p = await open(), row = p.locator('.it').filter({ hasText: L('Not turned into text yet', 'Chưa viết ra chữ được') }).first();
    await row.getByRole('button', { name: L('Try again', 'Thử lại') }).click(); await p.getByText(L('Still couldn’t make it out', 'Vẫn chưa nghe ra')).waitFor(); assert.equal((await p.calls('retry')).length, 1);
    await row.locator('.o').click(); await p.getByText(L('This recording is not text yet', 'Bản ghi này chưa thành chữ')).waitFor(); await p.shot('detail-waiting'); assert.equal(await p.getByRole('button', { name: L('Copy', 'Sao chép') }).count(), 0); await p.close();
  });
  await test('history: search and paging', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Open the full history', 'Mở toàn bộ lịch sử') }).click(); await p.locator('#find').waitFor(); await p.shot('history');
    await p.locator('ul').evaluate(e => { e.scrollTop = 1e6; }); await p.waitForTimeout(150);
    assert(await p.locator('.it').count() > 40);
    await p.locator('#find').fill(L('eggs', 'trứng')); await p.waitForTimeout(300);
    assert.equal(await p.locator('.it').count(), 15);
    await p.locator('#find').fill('zzz'); await p.getByText(L('Nothing matches', 'Không có câu nào khớp')).waitFor(); await p.close();
  });
  await test('detail: correct a word and teach it', async () => {
    const p = await open(); await p.locator('.it .o').first().click(); await p.locator('textarea').waitFor(); await p.shot('detail'); assert.equal(await p.getByRole('button', { name: L('Save changes', 'Lưu sửa') }).count(), 0);
    // the app plays it, the page shows how far it is
    const lit = () => p.locator('.wv i').evaluateAll(l => l.filter(e => e.style.background.includes('249')).length);
    await p.getByRole('button', { name: L('Play the recording', 'Nghe lại') }).click(); await p.getByRole('button', { name: L('Stop', 'Dừng'), exact: true }).waitFor(); await p.waitForFunction(() => [...document.querySelectorAll('.wv i')].filter(e => e.style.background.includes('249')).length > 10); await p.shot('detail-playing');
    await p.getByRole('button', { name: L('Play the recording', 'Nghe lại') }).waitFor(); assert.equal(await lit(), 0);
    await p.getByRole('button', { name: L('Play the recording', 'Nghe lại') }).click(); await p.getByRole('button', { name: L('Stop', 'Dừng'), exact: true }).click(); await p.waitForTimeout(60); assert.equal((await p.calls('play')).at(-1).id, null);
    await p.locator('textarea').fill(L('Let’s meet tomorrow, bring the summary', 'Mai mình họp, nhớ mang report')); await p.getByRole('button', { name: L('Save changes', 'Lưu sửa') }).click(); await p.shot('detail-learn');
    await p.getByRole('button', { name: L('Remember', 'Nhớ') }).click(); await p.waitForTimeout(80);
    assert.deepEqual((await p.calls('put'))[0].list[0], L({ from: 'report', to: 'summary' }, { from: 'báo cáo', to: 'report' }));
    await p.getByRole('button', { name: L('Original', 'Lời gốc') }).click(); await p.waitForTimeout(100); await p.shot('detail-raw');
    await p.getByRole('button', { name: L('Delete', 'Xóa') }).click(); assert.equal((await p.calls('remove')).length, 0);
    await p.getByRole('button', { name: L('Delete?', 'Xóa hẳn?') }).click(); await p.waitForTimeout(80); assert.equal((await p.calls('remove')).length, 1); await p.close();
  });
  await test('notes: speak into, save, edit', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Notes', 'Ghi chú') }).click(); await p.locator('#draft').waitFor(); await p.shot('notes');
    await p.locator('#draft').fill(L('Hello.', 'Xin chào.')); await p.evaluate(t => window.__emit('insert', t), L('See you.', 'Hẹn mai.'));
    assert.equal(await p.locator('#draft').inputValue(), L('Hello. See you.', 'Xin chào. Hẹn mai.'));
    await p.getByRole('button', { name: L('Save note', 'Lưu ghi chú') }).click(); await p.waitForTimeout(80);
    assert.equal(await p.locator('.it').count(), 2); assert.equal(await p.locator('#draft').inputValue(), '');
    await p.locator('.it .o').first().click(); await p.waitForTimeout(80); await p.shot('note-edit'); await p.close();
  });
  await test('meetings', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Notes', 'Ghi chú') }).click(); await p.getByRole('button', { name: L('Meetings', 'Cuộc họp') }).click(); await p.getByText(L('Record a meeting', 'Ghi cuộc họp')).waitFor(); await p.shot('meetings');
    await p.getByRole('button', { name: L('In person', 'Gặp trực tiếp') }).click(); await p.getByText(L('Records only the microphone', 'Chỉ ghi qua micro')).waitFor(); await p.shot('meetings-in-person'); assert.deepEqual((await p.calls('set')).at(-1).patch, { meet_online: false });
    await p.getByRole('button', { name: L('Online', 'Họp online') }).click(); await p.getByText(L('everything this computer plays', 'mọi tiếng máy đang phát')).waitFor();
    await p.getByText(L('Afternoon meeting', 'Cuộc họp chiều')).click(); await p.getByRole('button', { name: L('Transcript', 'Lời thoại') }).click(); await p.waitForTimeout(80); await p.shot('meeting-in-person'); assert.equal(await p.getByText(L('Them', 'Bên kia'), { exact: true }).count(), 0); await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click();
    await p.getByText(L('Record a meeting', 'Ghi cuộc họp')).click(); await p.getByText(L('Press to stop', 'Bấm để dừng')).waitFor(); await p.shot('meeting-on'); await p.getByText(L('Press to stop', 'Bấm để dừng')).click(); await p.getByText(L('Record a meeting', 'Ghi cuộc họp')).waitFor();
    await p.getByText(L('Morning meeting', 'Cuộc họp sáng')).click(); await p.getByText(L('You spoke', 'Bạn nói')).waitFor(); await p.shot('meeting'); await p.getByRole('button', { name: L('Transcript', 'Lời thoại') }).click(); await p.waitForTimeout(80); await p.shot('meeting-talk'); await p.close();
  });
  await test('hearing a meeting again', async () => {
    for (const os of ['windows', 'android']) {
      const p = await open(`index.html?os=${os}`), play = p.getByRole('button', { name: L('Play the recording', 'Nghe lại') }), hold = p.getByRole('button', { name: L('Pause', 'Tạm dừng') }), where = p.getByLabel(L('Position', 'Vị trí')), last = async () => (await p.calls('play')).at(-1), on = () => p.locator('.bub.now').count();
      await p.getByRole('button', { name: L('Notes', 'Ghi chú') }).click(); await p.getByRole('button', { name: L('Meetings', 'Cuộc họp') }).click(); await p.getByText(L('Morning meeting', 'Cuộc họp sáng')).click(); await p.getByText('0:00 / 45:00').waitFor(); await p.shot(`tape-${os}`);
      await play.click(); await hold.waitFor(); await p.getByText('0:02 / 45:00').waitFor(); assert.equal((await last()).from, 0);
      // the other half of the page, while it goes on
      const n = (await p.calls('play')).length; await p.getByRole('button', { name: L('Transcript', 'Lời thoại') }).click(); await hold.waitFor(); assert.equal((await p.calls('play')).length, n); assert.equal(await on(), 0);
      // from a line: that line is lit, and the end of what played before changes nothing
      await p.getByRole('button', { name: L('Play from 0:31', 'Nghe từ 0:31') }).click(); await p.getByText('0:33 / 45:00').waitFor(); assert.equal((await last()).from, 31); assert.equal(await p.locator('.bub').nth(1).evaluate(e => e.matches('.now')), true); assert.equal(await on(), 1); await hold.waitFor(); await p.shot(`tape-line-${os}`);
      // paused it stays where it is, moved it goes on from there
      await hold.click(); await play.waitFor(); assert.equal((await last()).id, null); await p.getByText('0:33 / 45:00').waitFor(); assert.equal(await on(), 0);
      await where.fill('600'); await p.getByText('10:00 / 45:00').waitFor(); assert.equal((await last()).id, null); await play.click(); await p.getByText('10:02 / 45:00').waitFor(); assert.equal((await last()).from, 600);
      await where.fill('2650'); await hold.waitFor(); assert.equal((await last()).from, 2650);
      // cut off by something else it stays there; played to the end it begins again
      await play.waitFor(); await p.getByText('44:12 / 45:00').waitFor(); await where.fill('2700'); await play.click(); await hold.waitFor(); await play.waitFor(); await p.getByText('0:00 / 45:00').waitFor();
      // leaving the page ends it
      await play.click(); await hold.waitFor(); await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.getByText(L('Record a meeting', 'Ghi cuộc họp')).waitFor(); await p.waitForTimeout(60); assert.equal((await last()).id, null); await p.close();
    }
  });
  await test('a sound file becomes text', async () => {
    const p = await open(), file = p.getByRole('button', { name: L('Turn an audio file into text', 'Lấy chữ từ file ghi âm') }), stop = p.getByRole('button', { name: L('Stop and delete', 'Dừng và xóa') });
    const [a, b] = [await p.locator('#talk').boundingBox(), await p.locator('.bring').boundingBox()]; assert(b.x >= a.x + a.width && b.y === a.y && b.height === a.height, 'the small key stands beside the big one');
    await file.click(); await p.getByText(L('Waiting its turn', 'Đang chờ tới lượt')).waitFor(); await p.shot('file-waits');
    const step = () => p.evaluate(() => window.__step());
    await step(); await p.getByText('42%').waitFor(); await p.shot('file-runs'); await stop.waitFor(); await step();
    // straight to the words, without sides, and copied without the times
    await p.getByText(L('how the ear works', 'cách tai hoạt động')).waitFor(); await p.shot('file-done'); assert.equal(await p.getByText(L('You', 'Bạn'), { exact: true }).count(), 0); await p.getByRole('button', { name: L('Delete recording', 'Xóa bản ghi') }).waitFor();
    await p.getByRole('button', { name: L('Copy', 'Sao chép') }).click(); assert.equal((await p.calls('copy'))[0].text, L('Good morning, everyone. Today we talk about how the ear works.\nLet’s start with the outer ear.', 'Chào cả lớp. Hôm nay ta nói về cách tai hoạt động.\nBắt đầu từ tai ngoài.'));
    await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.getByText(L('Lecture 4', 'Bài giảng 4')).waitFor(); await p.shot('file-listed');
    // another one, no longer wanted half way
    await p.getByRole('button', { name: L('Talk', 'Nói'), exact: true }).click(); await file.click(); await stop.waitFor(); await step(); await p.getByText('42%').waitFor(); await stop.click(); await p.getByRole('button', { name: L('Delete?', 'Xóa hẳn?') }).click(); await p.getByText(L('Record a meeting', 'Ghi cuộc họp')).waitFor(); assert.equal((await p.calls('meet')).at(-1).what, 'delete'); assert.equal(await p.getByText(L('Lecture 4', 'Bài giảng 4')).count(), 1);
    // something held over the window
    await p.evaluate(() => window.__emit('tauri://drag-enter', { paths: ['a.mp3'] })); await p.getByText(L('Drop to turn it into text', 'Thả vào để lấy chữ')).waitFor(); await p.shot('file-over'); await p.evaluate(() => window.__emit('tauri://drag-leave', null)); assert.equal(await p.locator('.drop').count(), 0); await p.close();
  });
  await test('a shared file opens by itself', async () => {
    const waits = L('Waiting its turn', 'Đang chờ tới lượt');
    // it was there before the page: straight to it, without the home page in between
    let p = await open('index.html?os=android&shared'); await p.getByText(waits).waitFor(); assert.equal(await p.locator('#talk').count(), 0); await p.shot('shared'); await p.close();
    // somebody who never opened the app sees the introduction first, then the file
    p = await open('index.html?os=android&shared&first'); assert.equal(await p.getByText(waits).count(), 0); const last = p.getByRole('button', { name: L('Start using it', 'Bắt đầu dùng') });
    for (let i = 0; i < 9 && !await last.count(); i++) { await p.getByRole('button', { name: L(/^(English, included|Later|Skip|Next)$/, /^(Tiếng Anh, có sẵn|Để sau|Bỏ qua|Tiếp)$/) }).first().click(); await p.waitForTimeout(60); }
    await last.click(); await p.getByText(waits).waitFor(); await p.close();
    // one that could not be read says why
    p = await open('index.html?os=android&shared=bad'); await p.getByText('a.m4a: ?').waitFor(); await p.locator('#talk').waitFor(); await p.close();
  });
  await test('who speaks in one recording', async () => {
    const p = await open('index.html?os=android&shared'), ai = p.getByRole('button', { name: L('Turn on AI to tell speakers apart', 'Bật AI để tách người nói') }), go = p.getByRole('button', { name: L('Tell speakers apart with AI', 'Tách người nói bằng AI') });
    await p.evaluate(() => { window.__step(); window.__step(); }); await ai.waitFor(); await p.shot('who-no-ai');
    await p.evaluate(() => window.__TAURI__.core.invoke('set', { patch: { ai: true } }).then(s => window.__emit('settings', s))); await p.getByRole('button', { name: L('Summary', 'Tóm tắt') }).click(); await p.getByRole('button', { name: L('Transcript', 'Lời thoại') }).click();
    // while the app does it by itself, nobody can ask for it a second time
    const redraw = ids => p.evaluate(ids => { window.__sorting = ids.length ? [window.__last] : []; window.__emit('meeting', window.__last); }, ids); await p.evaluate(async () => { window.__last = (await window.__TAURI__.core.invoke('meetings')).list[0].id; });
    await redraw([1]); const busy = p.getByRole('button', { name: L('Working out who speaks', 'Đang tách người nói') }); await busy.waitFor(); assert(await busy.isDisabled()); await redraw([]);
    await go.click(); const name = p.getByRole('button', { name: L('Speaker: Doctor', 'Người nói: Bác sĩ') }); await name.first().waitFor(); assert.equal(await name.count(), 2); await p.shot('who');
    // both sides of the page
    const [a, b] = await p.locator('.bub').evaluateAll(l => l.map(e => e.getBoundingClientRect().left)); assert(b > a, `${a} ${b}`);
    await p.getByRole('button', { name: L('Copy', 'Sao chép') }).click(); assert((await p.calls('copy'))[0].text.startsWith(L('Patient: Good morning, doctor', 'Bệnh nhân: Chào bác sĩ')));
    // one line was somebody else's
    await name.first().click(); await p.shot('who-menu'); await p.getByRole('option', { name: L('Patient', 'Bệnh nhân'), exact: true }).click(); await p.waitForFunction(() => window.__log.some(l => l[0] === 'fix')); assert.deepEqual((await p.calls('fix'))[0].line, [1, 1]); await p.waitForTimeout(200); assert.equal(await name.count(), 1);
    // and a name of their own; a redraw meanwhile takes nothing away
    await name.click(); await p.getByRole('option', { name: L('Rename Doctor…', 'Đổi tên Bác sĩ…') }).click(); const field = p.getByLabel(L('Name of the speaker', 'Tên người nói')); await field.fill('Lan'); await p.shot('who-rename');
    await p.evaluate(() => window.__emit('meeting', window.__log.findLast(l => l[0] === 'fix')[1].id)); await p.waitForTimeout(80); assert.equal(await field.inputValue(), 'Lan');
    await p.getByRole('button', { name: L('Save', 'Lưu'), exact: true }).click(); await p.getByRole('button', { name: L('Speaker: Lan', 'Người nói: Lan') }).waitFor(); assert.equal(await field.count(), 0); await p.close();
  });
  await test('what to do with a to-do', async () => {
    for (const os of ['windows', 'android']) {
      const p = await open(`index.html?os=${os}`), fixed = async () => (await p.calls('fix')).at(-1).todos, pick = async n => { await p.getByRole('button', { name: L(/^Options for/, /^Tùy chọn cho/) }).first().click(); await p.getByRole('option', { name: n, exact: true }).click(); await p.waitForTimeout(200); };
      await p.getByRole('button', { name: L('Notes', 'Ghi chú') }).click(); await p.getByRole('button', { name: L('Meetings', 'Cuộc họp') }).click(); await p.getByText(L('Morning meeting', 'Cuộc họp sáng')).click(); await p.locator('.ck').first().waitFor();
      const n = await p.locator('.ck').count(), was = (await p.locator('.tx').first().evaluate(e => e.firstChild.data)), had = await p.locator('.ck').first().isChecked();
      await p.locator('.ck').first().click(); await p.waitForTimeout(80); assert.equal((await fixed())[0].done, !had); assert.equal(await p.locator('.tx').first().evaluate(e => getComputedStyle(e).textDecorationLine), had ? 'none' : 'line-through');
      await p.getByRole('button', { name: L(/^Options for/, /^Tùy chọn cho/) }).first().click(); await p.shot(`todo-menu-${os}`); assert.equal(await p.getByRole('option', { name: L('Add to calendar', 'Thêm vào lịch') }).count(), os === 'android' ? 1 : 0); await p.keyboard.press('Escape'); await p.waitForTimeout(200);
      if (os === 'android') { await pick(L('Add to calendar', 'Thêm vào lịch')); await pick(L('Send to another app', 'Gửi sang app khác')); assert.deepEqual(await p.calls('hand'), [{ what: 'plan', text: was }, { what: 'share', text: was }]); }
      await pick(L('Edit', 'Sửa')); await p.getByLabel(L('To-do', 'Việc cần làm')).fill('ABC'); await p.shot('todo-edit'); await p.keyboard.press('Enter'); await p.getByText('ABC').waitFor(); assert.equal((await fixed())[0].text, 'ABC');
      await pick(L('Delete', 'Xóa')); assert.equal(await p.locator('.ck').count(), n - 1); await p.getByRole('button', { name: L('Undo', 'Hoàn tác') }).click(); await p.waitForTimeout(80); assert.equal(await p.locator('.ck').count(), n); await p.close();
    }
  });
  await test('words and snippets', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Words', 'Từ'), exact: true }).click(); await p.getByPlaceholder(L('get hub', 'đíp loi')).waitFor(); await p.shot('words');
    await p.getByPlaceholder(L('get hub', 'đíp loi')).fill('pi a'); await p.getByPlaceholder(L('GitHub', 'deploy')).fill('PR'); await p.getByRole('button', { name: L('Add word', 'Thêm từ') }).click(); await p.waitForTimeout(80);
    assert.deepEqual((await p.calls('put'))[0].list[0], { from: 'pi a', to: 'PR' });
    await p.getByRole('button', { name: L('Snippets', 'Đoạn tắt') }).click(); await p.waitForTimeout(80); await p.shot('snippets'); await p.getByRole('button', { name: L('Add a snippet', 'Thêm đoạn tắt') }).click(); await p.waitForTimeout(80); await p.shot('snippet-new'); await p.close();
  });
  await test('rewrite: AI off by default, key, sorting, choosing', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Rewrite', 'Viết lại') }).click(); await p.getByText(L('How much to clean up', 'Mức làm gọn')).waitFor({ state: 'attached' }); await p.shot('tidy');
    await p.getByRole('button', { name: L('Medium', 'Vừa') }).click(); await p.getByText(L('This level needs AI', 'Mức này cần AI')).waitFor(); await p.shot('tidy-needs-ai');
    assert.equal((await p.calls('set')).length, 0);
    await p.getByRole('button', { name: L('Turn on AI', 'Bật AI') }).click(); await p.getByText(L('Add an API key first', 'Thêm khóa API trước đã')).waitFor(); assert.equal(await p.evaluate(() => document.activeElement.id), 'key'); await p.shot('ai-new');
    await p.locator('#key').fill('sk-or-test'); await p.locator('#key').blur(); await p.waitForTimeout(150);
    assert.equal(await p.locator('#key').inputValue(), '');
    await p.locator('.sw').click(); await p.waitForTimeout(150); await p.shot('ai');
    assert.deepEqual((await p.calls('set')).at(-1).patch, { ai: true, level: 2, model: 'a/flash', think_off: false });
    await p.getByRole('button', { name: L('Cheapest', 'Rẻ nhất') }).click(); assert((await p.locator('.mrow').first().textContent()).includes('Nano'));
    await p.getByRole('button', { name: L('Smartest', 'Giỏi nhất') }).click(); await p.locator('.mrow').first().click(); await p.waitForTimeout(60);
    assert.equal((await p.calls('set')).at(-1).patch.model, 'c/big');
    assert.equal(await p.locator('.mrow[aria-pressed=true]').count(), 1); assert((await p.locator('.using').textContent()).startsWith(L('In use: Model With', 'Đang dùng Model With'))); await p.locator('.using').click(); await p.waitForTimeout(500); await p.shot('ai-chosen');
    await p.getByRole('button', { name: L(/^AI cost/, /^Chi phí AI/) }).click(); await p.getByText(L('What OpenRouter charged this key', 'OpenRouter tính cho khóa này')).waitFor(); await p.getByText(L('$0.038', '$0,038')).waitFor(); await p.shot('cost'); await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.locator('.sw').waitFor();
    // the plans of this computer: one works, the other is not there and may not leave the AI on
    await p.getByRole('button', { name: L('Claude plan', 'Gói Claude') }).click(); await p.getByText(L('Claude Code is ready', 'Claude Code đã sẵn sàng')).waitFor(); await p.shot('ai-claude'); assert(await p.locator('.sw').isChecked());
    await p.getByRole('button', { name: 'Model: Haiku' }).click(); await p.getByRole('option', { name: 'Sonnet' }).click(); await p.waitForTimeout(60); assert.deepEqual((await p.calls('set')).at(-1).patch, { claude: 'sonnet' });
    await p.getByRole('button', { name: L('Codex plan', 'Gói Codex') }).click(); await p.getByText(L('Codex was not found', 'Không thấy Codex')).waitFor(); await p.getByText(L('AI is off until Codex', 'AI tạm tắt tới khi cài xong Codex')).waitFor(); await p.shot('ai-codex'); assert.equal(await p.locator('.sw').isChecked(), false);
    // another service: its own key, its own models, or one typed by hand
    await p.getByRole('button', { name: 'API', exact: true }).click(); await p.getByRole('button', { name: L('Service: OpenRouter', 'Dịch vụ: OpenRouter') }).click(); await p.waitForTimeout(80); await p.shot('ai-services'); await p.getByRole('option', { name: 'OpenAI' }).click(); await p.getByText(L('Add the key to see the models', 'Thêm khóa để xem các model')).waitFor(); await p.shot('ai-openai');
    await p.locator('#key').fill('sk-test'); await p.locator('#key').blur(); await p.getByText('gpt-nano').waitFor(); await p.locator('#model').fill('gpt-mine'); await p.shot('ai-typed'); await p.getByText(L('Use “gpt-mine”', 'Dùng “gpt-mine”')).click(); await p.waitForTimeout(60); assert.deepEqual((await p.calls('set')).at(-1).patch, { model: 'gpt-mine', think_off: false });
    await p.locator('.sw').click(); await p.waitForTimeout(80); assert.deepEqual((await p.calls('set')).at(-1).patch, { ai: true, level: 2 });
    // with another address wanted there is nowhere to type a key until it is known
    await p.getByRole('button', { name: L('Service: OpenAI', 'Dịch vụ: OpenAI') }).click(); await p.getByRole('option', { name: L('Other address…', 'Địa chỉ khác…') }).click(); await p.locator('#api').waitFor(); assert.equal(await p.locator('#key').count(), 0); await p.shot('ai-address');
    await p.locator('#api').fill('http://localhost:11434/v1'); await p.locator('#api').blur(); await p.locator('#model').waitFor(); await p.getByText(L('AI is off until localhost:11434', 'AI tạm tắt tới khi cài xong localhost:11434')).waitFor(); await p.shot('ai-local');
    await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.locator('.fd').waitFor();
    await p.getByRole('button', { name: L('Tone', 'Giọng') }).click(); await p.waitForTimeout(80); await p.shot('tones'); await p.getByRole('button', { name: L('Templates', 'Mẫu') }).click(); await p.waitForTimeout(80); await p.shot('templates');
    await p.getByRole('button', { name: L('Add a template', 'Thêm mẫu') }).click(); await p.waitForTimeout(80); await p.shot('template-new'); await p.close();
  });
  await test('stats', async () => { const p = await open(); await p.getByRole('button', { name: L('Statistics', 'Thống kê') }).click(); await p.getByText(L('words you spoke', 'từ bạn đã nói')).waitFor(); await p.shot('stats'); await p.locator('.dk').nth(4).click(); await p.close(); });
  await test('languages: add, fail, remove, find', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByRole('button', { name: L(/^Spoken languages/, /^Ngôn ngữ nói/) }).click(); await p.locator('#find').waitFor(); await p.shot('langs');
    await p.getByRole('button', { name: L('Download Russian', 'Tải Tiếng Nga') }).click(); await p.getByText('42%').waitFor(); await p.shot('langs-loading');
    await p.getByRole('button', { name: L('Remove Russian', 'Bỏ Tiếng Nga') }).waitFor(); await p.shot('langs-three');
    await p.getByRole('button', { name: L('Download Korean', 'Tải Tiếng Hàn') }).click(); await p.getByText(L('Could not download', 'Không tải được')).waitFor(); await p.shot('langs-error');
    await p.getByRole('button', { name: L('Remove English', 'Bỏ Tiếng Anh') }).click(); await p.shot('langs-sure'); await p.locator('[data-code=en] button').click(); await p.getByRole('button', { name: L('Add English', 'Thêm Tiếng Anh') }).waitFor();
    assert.deepEqual((await p.calls('langs')).filter(c => c.what !== 'state').map(c => [c.what, c.code].join(' ')), ['add ru', 'add ko', 'drop en']);
    await p.locator('#find').fill(L('jap', 'nhat')); assert.equal(await p.locator('#find~ul .row').count(), 1); await p.locator('#find').fill('qqq'); await p.getByText(L('There is no such language', 'Không có ngôn ngữ này')).waitFor();
    await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click();
    await p.locator('.pick').click(); await p.getByRole('option', { name: L('Russian', 'Tiếng Nga'), exact: true }).waitFor(); await p.shot('menu-home'); await p.keyboard.press('Escape'); assert.equal(await p.locator('.menu').count(), 0);
    await p.locator('.pick').click(); await p.getByRole('option', { name: L('Russian', 'Tiếng Nga'), exact: true }).click(); await p.waitForTimeout(80); assert.equal((await p.calls('set')).at(-1).patch.lang, 'ru');
    await p.locator('.pick').click(); await p.getByRole('option', { name: L('Add a language', 'Thêm ngôn ngữ') }).click(); await p.locator('#find').waitFor(); await p.close();
  });
  await test('cost: offline and nothing spent', async () => {
    const p = await open('index.html?offline&empty'); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByRole('button', { name: /^AI/ }).click(); await p.locator('#key').fill('sk-or-test'); await p.locator('#key').blur(); await p.getByText(L('The key is saved', 'Đã lưu khóa')).first().waitFor();
    await p.getByRole('button', { name: L(/^AI cost/, /^Chi phí AI/) }).click(); await p.getByText(L('This is BlitzFlow’s own count', 'Đây là số app tự đếm')).waitFor(); await p.getByText(L('Nothing yet', 'Chưa có lần nào')).waitFor(); await p.shot('cost-offline');
    for (const _ of [1, 2, 3]) await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click().then(() => p.waitForTimeout(80)); await p.locator('.nav').waitFor(); await p.close();
  });
  await test('menu: keyboard, choosing, clicking beside it', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); const b = p.getByRole('button', { name: L(/^Keep text/, /^Giữ chữ/) }); await b.scrollIntoViewIfNeeded(); await b.click(); await p.locator('.menu').waitFor(); await p.waitForTimeout(200); await p.shot('menu-settings');
    const m = await p.locator('.menu').boundingBox(); assert(m.y >= 0 && m.y + m.height <= p.viewportSize().height && m.x >= 0 && m.x + m.width <= p.viewportSize().width, JSON.stringify(m));
    await p.keyboard.press('Home'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.waitForTimeout(80); assert.deepEqual((await p.calls('set')).at(-1).patch, { text_days: 30 }); assert.equal((await b.textContent()).trim(), L('30 days', '30 ngày'));
    await b.click(); await p.mouse.click(5, 100); assert.equal(await p.locator('.menu').count(), 0); assert.equal((await p.calls('set')).length, 1); await p.close();
  });
  await test('settings: updates', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByText(L('Automatic updates', 'Tự cập nhật')).click();
    assert.deepEqual((await p.calls('set')).at(-1), { patch: { auto_update: false } });
    await p.locator('#up').scrollIntoViewIfNeeded(); await p.shot('update-idle');
    await p.getByRole('button', { name: L('Check', 'Kiểm tra') }).click(); await p.getByText(L('Version 0.3.0 is available', 'Có bản 0.3.0')).waitFor(); await p.shot('update-found');
    await p.getByRole('button', { name: L('Update', 'Cập nhật') }).click(); await p.getByText('42%').waitFor(); await p.shot('update-loading');
    await p.getByRole('button', { name: L(/^Back/, /Quay lại/) }).click(); await p.getByRole('button', { name: L('Settings, update available', 'Cài đặt, có bản mới') }).waitFor(); await p.shot('update-dot');
    await p.getByRole('button', { name: L('Settings, update available', 'Cài đặt, có bản mới') }).click(); await p.getByText('42%').waitFor(); await p.shot('update-top'); await p.close();
  });
  await test('settings: the other language applies at once', async () => {
    const p = await open(), [mine, other, there] = L(['English', 'Tiếng Việt', 'vi'], ['Tiếng Việt', 'English', 'en']);
    const row = p.getByRole('button', { name: /^(App language|Ngôn ngữ app): / });
    await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await row.click(); await p.waitForTimeout(200); await p.shot('app-language');
    await p.getByRole('option', { name: other }).click(); await p.getByText(L('Giữ bản ghi âm', 'Keep recordings')).waitFor();
    assert.deepEqual((await p.calls('set')).at(-1).patch, { ui: there }); assert.equal(await p.evaluate(() => document.documentElement.lang), there); assert.equal((await row.textContent()).trim(), other);
    await p.getByRole('button', { name: L('Quay lại, Cài đặt', 'Back, Settings') }).click(); await p.getByText(L('Hôm nay', 'Today')).waitFor(); assert.deepEqual(await p.locator('.nav').innerText().then(t => t.split(/\s*\n\s*/)), L(['Nói', 'Ghi chú', 'Từ', 'Viết lại'], ['Talk', 'Notes', 'Words', 'Rewrite']));
    await p.getByRole('button', { name: L('Cài đặt', 'Settings') }).click(); await row.click(); await p.getByRole('option', { name: mine }).click(); await p.getByText(L('Keep recordings', 'Giữ bản ghi âm')).waitFor(); await p.close();
    // the button at the screen edge hears of it too
    const d = await open('dock.html', { width: 400, height: 260 }); await d.evaluate(ui => window.__emit('settings', { ui }), there); await d.getByRole('button', { name: L('Bấm để nói', 'Click to talk') }).waitFor({ state: 'attached' }); await d.close();
    // and the very first screen offers it
    const f = await open('index.html?first'); await f.getByRole('button', { name: other, exact: true }).click(); await f.getByText(L('Bạn nói', 'What language')).waitFor(); assert.deepEqual((await f.calls('set')).at(-1).patch, { ui: there }); await f.close();
  });
  await test('speech: over to OpenRouter, without TinyASR, and back', async () => {
    const p = await open(), side = name => p.getByRole('button', { name, exact: true }), here = L('On this device', 'Trên máy này'), S = () => p.evaluate(() => window.__TAURI__.core.invoke('set', { patch: {} }));
    await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByText(L('never sent anywhere', 'không gửi đi đâu')).waitFor({ state: 'attached' }); await p.getByRole('button', { name: L(/^Speech recognition/, /^Nhận dạng giọng nói/) }).click();
    await p.getByText(L('Takes 81 MB', 'Chiếm 81 MB')).waitFor(); await p.shot('speech-here');
    // looking at the other side sends nothing yet
    await side('OpenRouter').click(); await p.locator('.mrow').first().waitFor(); await p.shot('speech-no-key'); assert.equal((await p.calls('set')).length, 0);
    await p.locator('#key').fill('sk-or-test'); await p.locator('#key').blur(); await p.getByText(L('In use: Transcribe 2.5', 'Đang dùng Transcribe 2.5')).waitFor(); await p.waitForTimeout(2800); await p.shot('speech-cloud');
    assert.deepEqual((await p.calls('set'))[0].patch, { cloud: true, stt: { model: 'f/transcribe', terms: 1000, times: true } }); assert.equal(await p.locator('#key').count(), 0);
    await side(L('Cheapest', 'Rẻ nhất')).click(); assert.deepEqual(await p.locator('.mrow .one').allTextContents(), ['Open Ear', 'Transcribe 2.5', 'Scribe With A Very Long Name To Test Cutting', 'Ear Mini']); await p.locator('.mrow').first().click(); await p.waitForTimeout(60); assert.equal((await S()).stt.model, 'g/open');
    // deleting asks once more
    await p.getByRole('button', { name: L('Delete TinyASR', 'Xóa TinyASR') }).click(); assert.equal((await S()).no_local, false); await p.shot('speech-sure'); await p.locator('.k.c').click(); await p.getByText(L('freed 81 MB', 'trống thêm 81 MB')).waitFor(); assert.equal((await S()).no_local, true); await p.shot('speech-deleted');
    await side(here).click(); await p.shot('speech-gone'); assert.equal((await S()).cloud, true);
    await p.getByRole('button', { name: L('Download 76 MB', 'Tải 76 MB') }).click(); await p.getByText('42%').waitFor(); await p.shot('speech-loading'); await p.getByText(L('Takes 81 MB', 'Chiếm 81 MB')).waitFor(); assert.deepEqual(await S().then(s => [s.cloud, s.no_local]), [false, false]); await p.close();
  });
  await test('speech: what the other pages say about it', async () => {
    const p = await open('index.html?cloud'); await p.shot('home-cloud'); await p.getByRole('button', { name: 'OpenRouter' }).click(); await p.getByText(L('by length of text', 'tính theo chữ')).first().waitFor(); await p.getByRole('button', { name: L(/^Back/, /^Quay lại/) }).click();
    await p.evaluate(vi => window.__emit('state', { phase: 'done', text: 'a', words: 1, local: true, note: vi ? 'Không kết nối được OpenRouter.' : 'Could not reach OpenRouter.' }), ui === 'vi'); await p.getByText(L('Recognized on this device. Could not reach', 'Đã nhận dạng trên máy. Không kết nối')).waitFor();
    await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByText(L('Your recordings are sent to OpenRouter', 'Bản ghi âm được gửi tới OpenRouter')).waitFor({ state: 'attached' }); assert.equal(await p.getByText(L('never sent anywhere', 'không gửi đi đâu')).count(), 0);
    await p.getByRole('button', { name: /^AI/ }).first().click(); await p.getByRole('button', { name: L('Remove key', 'Xóa khóa') }).click(); await p.getByText(L('Speech is recognized on this device again', 'Tiếng nói lại được nhận dạng trên máy')).waitFor(); assert.deepEqual((await p.calls('ai_key')).at(-1), { key: '', api: 'https://openrouter.ai/api/v1' }); await p.close();
    const q = await open('index.html?cloud&offline'); await q.getByRole('button', { name: 'OpenRouter' }).click(); await q.getByText(L('Could not get the list', 'Không tải được danh sách')).waitFor(); await q.shot('speech-offline'); await q.close();
  });
  await test('settings: new shortcut', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByText(L('Hold to talk', 'Giữ để nói')).waitFor(); await p.shot('settings');
    await p.getByText(L('Hold to talk', 'Giữ để nói')).click(); await p.waitForTimeout(100); assert.deepEqual((await p.calls('set'))[0].patch.binds.hold, ['F9']);
    await p.locator('.grow').evaluate(e => { e.scrollTop = 1e6; }); await p.shot('settings-end'); await p.close();
  });
  await test('first run', async () => {
    const p = await open('index.html?first'); await p.shot('welcome-lang'); if (ui === 'vi') await p.getByRole('button', { name: 'Tiếng Việt, tải 37 MB' }).click(); else { await p.getByRole('button', { name: 'Other languages' }).click(); await p.getByRole('button', { name: 'Download Russian' }).click(); }
    await p.getByText('42%').waitFor(); await p.shot('welcome-loading'); if (ui === 'en') { await p.getByRole('button', { name: 'Remove Russian' }).waitFor(); await p.getByRole('button', { name: /^Back/ }).click(); } await p.getByText(L('Say any sentence you like', 'Hôm nay trời đẹp')).waitFor(); await p.shot('welcome'); const k = await p.locator('#talk button').boundingBox();
    await p.mouse.move(180, k.y + 90); await p.mouse.down(); await p.waitForTimeout(300); await p.shot('welcome-on'); await p.mouse.up(); const next = p.getByRole('button', { name: L('Next', 'Tiếp'), exact: true }); await next.waitFor(); await p.shot('welcome-done'); await next.click();
    // words land in the box, which has the cursor from the start
    await p.locator('#field').waitFor(); await p.shot('welcome-apps'); await p.evaluate(() => window.__TAURI__.core.invoke('talk', { what: 'start' }).then(() => window.__TAURI__.core.invoke('talk', { what: 'stop' }))); await p.waitForTimeout(120);
    assert.equal(await p.locator('#field').inputValue(), L('It’s a lovely day, let’s get some coffee.', 'Hôm nay trời đẹp, mình đi cà phê nhé.')); await p.shot('welcome-apps-done'); await next.click();
    await practise(p); await next.click();
    await p.locator('.pane').waitFor(); await p.shot('welcome-says'); await p.getByRole('button', { name: L(/^Back/, /^Quay lại/) }).click(); await p.locator('.desk').waitFor(); await next.click();
    await p.getByRole('button', { name: L('Start using it', 'Bắt đầu dùng') }).click(); await p.locator('.nav').waitFor(); assert.deepEqual((await p.calls('set'))[0].patch, { welcomed: true }); await p.close();
  });
  await test('introduction again, from Settings', async () => {
    const p = await open(); await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByRole('button', { name: L('How to use BlitzFlow', 'Cách dùng BlitzFlow') }).click(); await p.locator('#talk').waitFor(); assert.equal(await p.locator('.way i').count(), 4); await p.shot('again');
    await p.locator('#skip').click(); for (let i = 0; i < 2; i++) { await p.getByRole('button', { name: L('Next', 'Tiếp'), exact: true }).click(); await p.waitForTimeout(80); }
    await p.getByRole('button', { name: L('Start using it', 'Bắt đầu dùng') }).click(); await p.getByText(L('Keep recordings', 'Giữ bản ghi âm')).waitFor(); assert.equal((await p.calls('set')).length, 0); await p.close();
  });
  await test('phone', async () => {
    const p = await open('index.html?first&os=android', { width: 412, height: 860 }); await p.getByRole('button', { name: L('English, included', 'Tiếng Anh, có sẵn') }).click(); await p.waitForTimeout(100); await p.shot('phone-perms'); await p.evaluate(() => window.__emit('perms', { mic: true, access: true })); await p.waitForTimeout(100); await p.shot('phone-welcome'); await p.getByText(L('Skip', 'Bỏ qua')).click(); await p.locator('.desk').waitFor(); await p.shot('phone-apps'); await p.getByRole('button', { name: L('Start using it', 'Bắt đầu dùng') }).click(); await p.locator('.nav').waitFor(); await p.shot('phone-home');
    for (const width of [320, 360, 393]) { await p.setViewportSize({ width, height: 760 }); await p.shot(`phone-home-${width}`); }
    // only a key works on a phone, and it plays recordings by itself
    await p.getByRole('button', { name: L('Settings', 'Cài đặt') }).click(); await p.getByRole('button', { name: /^AI/ }).click(); await p.locator('#key').waitFor(); await p.shot('phone-ai'); assert.equal(await p.getByRole('button', { name: L('Claude plan', 'Gói Claude') }).count(), 0); await p.close();
  });
  // what the page says is there must be all there is, shadows included
  const covered = async (p, name) => {
    const s = (await p.calls('dock')).filter(d => d.what === 'size').at(-1);
    const cut = await p.evaluate(s => [...document.querySelectorAll('.k,.pane')].filter(e => { const r = e.getBoundingClientRect(); return getComputedStyle(e).boxShadow.split(/,(?![^(]*\))/).filter(s => !s.includes('inset')).some(q => { const [x, y, b, g] = q.match(/-?[\d.]+px/g).map(parseFloat); return r.right + x + b + g > s.x + s.w + .5 || r.left + x - b - g < s.x - .5 || r.top + y - b - g < s.y - .5 || r.bottom + y + b + g > s.y + s.h + .5; }); }).map(e => e.textContent), s);
    assert.deepEqual(cut, [], name); assert.equal(s.dpr, 1);
    assert(s.x >= 0 && s.y >= 0 && s.x + s.w <= p.viewportSize().width + .5 && s.y + s.h <= p.viewportSize().height + .5, `${name}: ${JSON.stringify(s)}`);
    return s;
  };
  const STAGE = { width: 440, height: 360 }, LOOSE = { phase: 'loose', item: 5, words: 20, why: L('You switched to another app', 'Bạn đã chuyển sang app khác'), text: L('Let’s meet at 3 tomorrow, and bring the report so that everyone can read it before we decide.', 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo để cả nhóm xem trước khi chốt.') };
  await test('dock: every state', async () => {
    const p = await open('dock.html', STAGE); await p.evaluate(() => { document.documentElement.style.background = '#8896a8'; window.__emit('dock', { out: true, edge: 'bottom', mid: 220 }); }); await p.waitForTimeout(100);
    const st = async (name, v) => { await p.evaluate(v => window.__emit('state', v), v); await p.waitForTimeout(80); await p.shot('dock-' + name); await covered(p, name); };
    await p.shot('dock-idle'); await st('on', { phase: 'listening', app: 'Slack' });
    await p.evaluate(() => { for (let i = 0; i < 18; i++) window.__emit('level', Math.abs(Math.sin(i)) * .12); });
    await st('free', { phase: 'listening', free: true }); await p.getByRole('button', { name: L('Stop and paste', 'Dừng và dán') }).click(); assert.equal((await p.calls('talk')).at(-1).what, 'stop');
    await p.waitForTimeout(80); await st('writing', { phase: 'writing' }); await st('done', { phase: 'done', words: 12 }); await p.getByText(L('Undo', 'Hoàn tác')).click(); assert.equal((await p.calls('undo')).length, 1);
    await st('error', { phase: 'error', text: L('Couldn’t make that out. Try again.', 'Chưa nghe ra. Bạn nói lại nhé.') }); await st('error-mic', { phase: 'error', text: L('No sound was heard.', 'Không nghe thấy tiếng.'), mic: true });
    await st('loose', LOOSE);
    await p.getByText(L('Paste here', 'Dán vào đây')).click(); assert.deepEqual((await p.calls('paste'))[0], { id: 5 });
    await p.getByText(L('Copy', 'Sao chép')).click(); assert.equal((await p.calls('copy'))[0].id, 5); await p.waitForTimeout(1300); assert.equal(await p.locator('.pane').count(), 0);
    // against every edge, and in its corners
    for (const [edge, mid] of [['left', 180], ['top', 220], ['right', 20], ['bottom', 430]]) { await p.evaluate(v => window.__emit('dock', v), { out: true, edge, mid }); await p.evaluate(v => window.__emit('state', v), LOOSE); await p.waitForTimeout(60); const s = await covered(p, edge); assert(({ left: s.x, top: s.y, right: 440 - s.x - s.w, bottom: 360 - s.y - s.h })[edge] < 1, edge); await p.evaluate(() => window.__emit('state', { phase: 'idle' })); }
    // a drag must not count as a click
    const g = await p.locator('.idle').boundingBox(), before = (await p.calls('talk')).length; await p.mouse.move(g.x + 9, g.y + 9); await p.mouse.down(); await p.mouse.move(g.x - 60, g.y + 30, { steps: 4 }); await p.mouse.up();
    const d = (await p.calls('dock')).map(x => x.what); assert(d.includes('drag') && d.includes('drop')); assert.equal((await p.calls('talk')).length, before); await p.close();
  });
  await timed('dock: one key that changes its shape, never cut and never jumping', async () => {
    const p = await open('dock.html', STAGE, 'no-preference'); await p.evaluate(() => window.__emit('dock', { out: true, edge: 'bottom', mid: 220 })); await p.waitForTimeout(500);
    // every frame: the shape of the main key, and what Rust was told
    const film = (v, ms = 520) => p.evaluate(async ([v, ms]) => { const f = [], t = performance.now(); window.__emit('state', v); while (performance.now() - t < ms) { await new Promise(requestAnimationFrame); const e = document.querySelector('.slot > :not(.ghost)'), r = e.getBoundingClientRect(), s = window.__log.filter(l => l[0] === 'dock' && l[1].what === 'size').at(-1)[1]; f.push({ w: r.width, h: r.height, x: r.left, mid: r.left + r.width / 2, in: r.left >= s.x - .5 && r.right <= s.x + s.w + .5 && r.top >= s.y - .5 && r.bottom <= s.y + s.h + .5 }); } return f; }, [v, ms]);
    // the very first time the graphics card still has to learn the shapes, once per computer
    for (const v of [{ phase: 'listening' }, LOOSE, { phase: 'idle' }]) await film(v);
    let w = 50, h = 28;
    for (const v of [{ phase: 'listening' }, { phase: 'writing' }, { phase: 'done', words: 12 }, LOOSE, { phase: 'idle' }]) {
      const f = await film(v), end = f.at(-1);
      assert(Math.abs(f[0].w - w) < Math.max(30, Math.abs(end.w - w) * .5) && Math.abs(f[0].h - h) < Math.max(12, Math.abs(end.h - h) * .5), `${v.phase} begins with ${JSON.stringify(f[0])}, was ${w}x${h}`);
      assert(f.every(x => x.in), `${v.phase}: outside of what is shown`);
      assert(new Set(f.map(x => Math.round(x.w))).size > 4, `${v.phase}: jumps`);
      ({ w, h } = end); await covered(p, v.phase); assert.equal(await p.locator('.ghost,.mo').count(), 0);
    }
    // interrupted half way it goes on from there
    await film({ phase: 'listening' }, 90); const half = (await film({ phase: 'writing' }, 30))[0]; assert(half.w > 52 && half.w < 190, JSON.stringify(half));
    // and leaves over the edge
    await p.waitForTimeout(600); await p.evaluate(() => window.__emit('dock', { out: false })); await p.waitForTimeout(80); const y = await p.locator('#box').evaluate(e => new DOMMatrix(getComputedStyle(e).transform).f); assert(y > 0 && y < 78, String(y)); await p.waitForTimeout(250); assert.equal(await p.locator('#box').evaluate(e => getComputedStyle(e).opacity), '0'); await p.close();
  });
  await timed('pages slide, and what they share stands still', async () => {
    const p = await open('index.html', undefined, 'no-preference'); await p.evaluate(() => { window.__nav = document.querySelector('.nav'); });
    const x = async sel => p.locator(sel).first().evaluate(e => new DOMMatrix(getComputedStyle(e).transform).e);
    await p.getByRole('button', { name: L('Rewrite', 'Viết lại') }).click(); await p.waitForTimeout(50); assert(await x('.pg') > 0); assert(await p.evaluate(() => window.__nav === document.querySelector('.nav') && window.__nav.isConnected));
    await p.waitForTimeout(400); await p.getByRole('button', { name: L('Templates', 'Mẫu') }).click(); await p.waitForTimeout(50); assert(await x('.thumb') < 0); assert.equal(await x('.tabs'), 0); await p.waitForTimeout(400); assert.equal(await x('.thumb'), 0);
    const [t, b] = [await p.locator('.thumb').boundingBox(), await p.locator('.tabs [aria-pressed=true]').boundingBox()]; assert(Math.abs(t.x - b.x) < 1 && Math.abs(t.width - b.width) < 1, JSON.stringify([t, b]));
    await p.getByRole('button', { name: L('Notes', 'Ghi chú') }).click(); await p.waitForTimeout(50); assert(await x('.plate') < 0); await p.getByRole('button', { name: L('Talk', 'Nói'), exact: true }).click(); await p.waitForTimeout(400);
    await p.locator('.pick').click(); await p.waitForTimeout(300); await p.keyboard.press('Escape'); await p.waitForTimeout(250); assert.equal(await p.locator('.menu').count(), 0); await p.close();
  });
  await test('the window gets its size before anybody sees it', async () => {
    const p = await open('index.html', { width: 365, height: 626 }); assert.deepEqual((await p.calls('window')).slice(0, 2), [{ what: 'fit', dpr: 1 }, { what: 'ready' }]); await p.close();
    const q = await open('index.html', { width: 420, height: 720 }); assert.deepEqual(await q.calls('window'), [{ what: 'ready' }]); assert(await q.evaluate(() => { const l = window.__log.map(l => l[0]); return l.indexOf('window') > l.indexOf('history'); })); await q.close();
  });
  };
  await Promise.all(['en', 'vi'].map(suite));
  await Promise.all([1, 2, 3, 4, 5, 6].map(() => work(many)));
  await work(alone);
  if (errors.length) { console.log('FAIL page errors\n     ' + errors.join('\n     ')); process.exitCode = 1; } else console.log('ok   no page errors');
  await b.close(); srv.close();
})();
