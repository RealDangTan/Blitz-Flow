// node tests/ui/run.cjs [folder for screenshots]
const { chromium } = require('playwright'), http = require('http'), fs = require('fs'), path = require('path'), assert = require('assert');
const ui = path.join(__dirname, '../../ui'), shots = process.argv[2], types = { js: 'text/javascript', css: 'text/css', html: 'text/html', woff2: 'font/woff2' };
const srv = http.createServer((q, r) => { const p = path.join(ui, q.url.split('?')[0]); if (!fs.existsSync(p) || !p.startsWith(ui)) { r.writeHead(404); return r.end(); } r.writeHead(200, { 'content-type': types[p.split('.').pop()] ?? '' }); fs.createReadStream(p).pipe(r); });
(async () => {
  await new Promise(r => srv.listen(0, r));
  const url = `http://localhost:${srv.address().port}/`, b = await chromium.launch({ channel: process.env.CHANNEL }), errors = [];
  let n = 0;
  const open = async (file = 'index.html', size = { width: +(process.env.W ?? 420), height: +(process.env.H ?? 720) }) => {
    const p = await b.newPage({ viewport: size, screen: { width: 1920, height: 1080 } });
    p.setDefaultTimeout(6000);
    p.on('pageerror', e => errors.push(String(e)));
    p.on('console', m => m.type() === 'error' && !m.text().includes('404') && errors.push(m.text()));
    await p.addInitScript({ path: path.join(__dirname, 'mock.js') });
    await p.goto(url + file); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(120);
    p.shot = async name => {
      await p.waitForTimeout(60);
      if (shots) await p.screenshot({ path: `${shots}/${String(++n).padStart(2, '0')}-${name}.png`, omitBackground: true });
      // nothing may stick out sideways or be cut off without an ellipsis
      const bad = await p.evaluate(() => [...document.querySelectorAll('button,span,p,h1,h2,strong,dd,dt')].filter(e => {
        const r = e.getBoundingClientRect(); if (!r.width || !e.textContent.trim() || e.closest('.vh,.xl,.words,.flood')) return false;
        return r.right > innerWidth + 1 || r.left < -4 || (e.matches('button') && e.scrollWidth > e.clientWidth + 1 && !e.querySelector('.one,.cl'));
      }).map(e => e.textContent.trim().slice(0, 40)));
      assert.deepEqual(bad, [], `${name}: does not fit`);
    };
    p.calls = name => p.evaluate(n => window.__log.filter(l => l[0] === n).map(l => l[1]), name);
    return p;
  };
  const test = async (name, f) => { try { await f(); console.log('ok   ' + name); } catch (e) { console.log('FAIL ' + name + '\n     ' + String(e.message).slice(0, 700)); process.exitCode = 1; } };

  await test('home: history rows, copy, talk', async () => {
    const p = await open(); await p.shot('home');
    const full = await p.locator('.it').evaluateAll(l => { const b = l[0].parentElement.getBoundingClientRect(); return l.filter(e => e.getBoundingClientRect().bottom <= b.bottom).length; });
    assert(full >= 4, `only ${full} rows visible`);
    await p.getByRole('button', { name: 'Sao chép' }).first().click();
    assert((await p.calls('copy'))[0].text.startsWith('Mai mình họp'));
    const k = await p.locator('#talk button').boundingBox();
    await p.mouse.move(k.x + 80, k.y + 40); await p.mouse.down(); await p.waitForTimeout(550); await p.shot('listening');
    assert.equal(await p.locator('#legend').textContent(), 'Thả để xong');
    await p.mouse.up(); await p.waitForTimeout(300);
    assert.deepEqual((await p.calls('talk')).map(x => x.what), ['start', 'stop']);
    assert((await p.locator('.it').first().textContent()).includes('Hôm nay trời đẹp'));
    // hands free, then one press ends it
    await p.mouse.down(); await p.waitForTimeout(500); await p.evaluate(() => window.__emit('state', { phase: 'listening', free: true })); await p.mouse.up();
    assert.equal(await p.locator('#legend').textContent(), 'Bấm để xong');
    await p.mouse.down(); await p.mouse.up();
    assert.deepEqual((await p.calls('talk')).map(x => x.what), ['start', 'stop', 'start', 'stop']);
    await p.close();
  });
  await test('home: empty, and the error message', async () => {
    const p = await open('index.html?empty'); await p.shot('home-empty');
    await p.evaluate(() => window.__emit('state', { phase: 'error', text: 'Không nghe thấy tiếng.', mic: true }));
    await p.getByRole('button', { name: 'Đổi micro' }).click(); await p.getByText('Giữ bản ghi âm').waitFor(); await p.close();
  });
  await test('home: a language that finished loading shows up', async () => {
    const p = await open('index.html?first&os=android'); await p.evaluate(() => window.__TAURI__.core.invoke('set', { patch: { welcomed: true } })); await p.getByRole('button', { name: 'Tiếng Anh, có sẵn' }).click(); await p.getByText('Để sau').click(); await p.locator('.pick').getByText('Tiếng Anh').waitFor();
    await p.evaluate(() => window.__TAURI__.core.invoke('langs', { what: 'add', code: 'vi' })); await p.locator('.pick').getByText('Anh, Việt').waitFor(); await p.close();
  });
  await test('history: search and paging', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Mở toàn bộ lịch sử' }).click(); await p.locator('#find').waitFor(); await p.shot('history');
    await p.locator('ul').evaluate(e => { e.scrollTop = 1e6; }); await p.waitForTimeout(150);
    assert(await p.locator('.it').count() > 40);
    await p.locator('#find').fill('trứng'); await p.waitForTimeout(300);
    assert.equal(await p.locator('.it').count(), 15);
    await p.locator('#find').fill('zzz'); await p.getByText('Không có câu nào khớp').waitFor(); await p.close();
  });
  await test('detail: correct a word and teach it', async () => {
    const p = await open(); await p.locator('.it .o').first().click(); await p.locator('textarea').waitFor(); await p.shot('detail');
    await p.locator('textarea').fill('Mai mình họp, nhớ mang report'); await p.getByRole('button', { name: 'Lưu sửa' }).click(); await p.shot('detail-learn');
    await p.getByRole('button', { name: 'Nhớ' }).click(); await p.waitForTimeout(80);
    assert.deepEqual((await p.calls('put'))[0].list[0], { from: 'báo cáo', to: 'report' });
    await p.getByRole('button', { name: 'Lời gốc' }).click(); await p.waitForTimeout(100); await p.shot('detail-raw');
    await p.getByRole('button', { name: 'Xóa' }).click(); assert.equal((await p.calls('remove')).length, 0);
    await p.getByRole('button', { name: 'Xóa hẳn?' }).click(); await p.waitForTimeout(80); assert.equal((await p.calls('remove')).length, 1); await p.close();
  });
  await test('notes: speak into, save, edit', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Ghi chú' }).click(); await p.locator('#draft').waitFor(); await p.shot('notes');
    await p.locator('#draft').fill('Xin chào.'); await p.evaluate(() => window.__emit('insert', 'Hẹn mai.'));
    assert.equal(await p.locator('#draft').inputValue(), 'Xin chào. Hẹn mai.');
    await p.getByRole('button', { name: 'Lưu ghi chú' }).click(); await p.waitForTimeout(80);
    assert.equal(await p.locator('.it').count(), 2); assert.equal(await p.locator('#draft').inputValue(), '');
    await p.locator('.it .o').first().click(); await p.waitForTimeout(80); await p.shot('note-edit'); await p.close();
  });
  await test('meetings', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Ghi chú' }).click(); await p.getByRole('button', { name: 'Cuộc họp' }).click(); await p.getByText('Ghi cuộc họp').waitFor(); await p.shot('meetings');
    await p.getByText('Ghi cuộc họp').click(); await p.getByText('Bấm để dừng').waitFor(); await p.shot('meeting-on'); await p.getByText('Bấm để dừng').click(); await p.getByText('Ghi cuộc họp').waitFor();
    await p.getByText('Cuộc họp sáng').click(); await p.getByText('Bạn nói').waitFor(); await p.shot('meeting'); await p.getByRole('button', { name: 'Lời thoại' }).click(); await p.waitForTimeout(80); await p.shot('meeting-talk'); await p.close();
  });
  await test('words and snippets', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Từ', exact: true }).click(); await p.getByPlaceholder('đíp loi').waitFor(); await p.shot('words');
    await p.getByPlaceholder('đíp loi').fill('pi a'); await p.getByPlaceholder('deploy').fill('PR'); await p.getByRole('button', { name: 'Thêm từ' }).click(); await p.waitForTimeout(80);
    assert.deepEqual((await p.calls('put'))[0].list[0], { from: 'pi a', to: 'PR' });
    await p.getByRole('button', { name: 'Đoạn tắt' }).click(); await p.waitForTimeout(80); await p.shot('snippets'); await p.getByRole('button', { name: 'Thêm đoạn tắt' }).click(); await p.waitForTimeout(80); await p.shot('snippet-new'); await p.close();
  });
  await test('rewrite: AI off by default, key, sorting, choosing', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Viết lại' }).click(); await p.getByText('Mức làm gọn').waitFor({ state: 'attached' }); await p.shot('tidy');
    await p.getByRole('button', { name: 'Vừa' }).click(); await p.getByText('Mức này cần AI').waitFor(); await p.shot('tidy-needs-ai');
    assert.equal((await p.calls('set')).length, 0);
    await p.getByRole('button', { name: 'Bật AI' }).click(); await p.getByText('Thêm khóa OpenRouter').waitFor();
    await p.locator('#key').fill('sk-or-test'); await p.locator('#key').blur(); await p.waitForTimeout(150);
    assert.equal(await p.locator('#key').inputValue(), '');
    await p.locator('.sw').click(); await p.waitForTimeout(150); await p.shot('ai');
    assert.deepEqual((await p.calls('set')).at(-1).patch, { ai: true, level: 2, model: 'a/flash', think_off: false });
    await p.getByRole('button', { name: 'Rẻ nhất' }).click(); assert((await p.locator('.mrow').first().textContent()).includes('Nano'));
    await p.getByRole('button', { name: 'Giỏi nhất' }).click(); await p.locator('.mrow').first().click(); await p.waitForTimeout(60);
    assert.equal((await p.calls('set')).at(-1).patch.model, 'c/big');
    assert.equal(await p.locator('.mrow[aria-pressed=true]').count(), 1); assert((await p.locator('.using').textContent()).startsWith('Đang dùng Model Rất Dài')); await p.locator('.using').click(); await p.waitForTimeout(500); await p.shot('ai-chosen');
    await p.getByRole('button', { name: /^Chi phí AI/ }).click(); await p.getByText('OpenRouter tính cho khóa này').waitFor(); await p.getByText('$0,038').waitFor(); await p.shot('cost'); await p.getByRole('button', { name: /Quay lại/ }).click(); await p.locator('.sw').waitFor();
    await p.locator('.sw').click(); await p.waitForTimeout(80); assert.deepEqual((await p.calls('set')).at(-1).patch, { ai: false });
    await p.getByRole('button', { name: 'Giọng' }).click(); await p.waitForTimeout(80); await p.shot('tones'); await p.getByRole('button', { name: 'Mẫu' }).click(); await p.waitForTimeout(80); await p.shot('templates');
    await p.getByRole('button', { name: 'Thêm mẫu' }).click(); await p.waitForTimeout(80); await p.shot('template-new'); await p.close();
  });
  await test('stats', async () => { const p = await open(); await p.getByRole('button', { name: 'Thống kê' }).click(); await p.getByText('từ bạn đã nói').waitFor(); await p.shot('stats'); await p.locator('.dk').nth(4).click(); await p.close(); });
  await test('languages: add, fail, remove, find', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Cài đặt' }).click(); await p.getByRole('button', { name: /^Ngôn ngữ/ }).click(); await p.locator('#find').waitFor(); await p.shot('langs');
    await p.getByRole('button', { name: 'Tải Tiếng Nga' }).click(); await p.getByText('42%').waitFor(); await p.shot('langs-loading');
    await p.getByRole('button', { name: 'Bỏ Tiếng Nga' }).waitFor(); await p.shot('langs-three');
    await p.getByRole('button', { name: 'Tải Tiếng Hàn' }).click(); await p.getByText('Không tải được').waitFor(); await p.shot('langs-error');
    await p.getByRole('button', { name: 'Bỏ Tiếng Anh' }).click(); await p.shot('langs-sure'); await p.locator('[data-code=en] button').click(); await p.getByRole('button', { name: 'Thêm Tiếng Anh' }).waitFor();
    assert.deepEqual((await p.calls('langs')).filter(c => c.what !== 'state').map(c => [c.what, c.code].join(' ')), ['add ru', 'add ko', 'drop en']);
    await p.locator('#find').fill('nhat'); assert.equal(await p.locator('#find~ul .row').count(), 1); await p.locator('#find').fill('qqq'); await p.getByText('Không có ngôn ngữ này').waitFor();
    await p.getByRole('button', { name: /Quay lại/ }).click(); await p.getByRole('button', { name: /Quay lại/ }).click();
    await p.locator('.pick').click(); await p.getByRole('option', { name: 'Tiếng Nga' }).waitFor(); await p.shot('menu-home'); await p.keyboard.press('Escape'); assert.equal(await p.locator('.menu').count(), 0);
    await p.locator('.pick').click(); await p.getByRole('option', { name: 'Tiếng Nga' }).click(); await p.waitForTimeout(80); assert.equal((await p.calls('set')).at(-1).patch.lang, 'ru');
    await p.locator('.pick').click(); await p.getByRole('option', { name: 'Thêm ngôn ngữ' }).click(); await p.locator('#find').waitFor(); await p.close();
  });
  await test('cost: offline and nothing spent', async () => {
    const p = await open('index.html?offline&empty'); await p.getByRole('button', { name: 'Cài đặt' }).click(); await p.getByText('Giữ chữ').waitFor(); assert.equal(await p.getByText('Chi phí AI').count(), 0);
    await p.getByRole('button', { name: /Quay lại/ }).click(); await p.getByRole('button', { name: 'Viết lại' }).click(); await p.getByRole('button', { name: 'AI', exact: true }).click(); await p.locator('#key').fill('sk-or-test'); await p.locator('#key').blur(); await p.getByText('Đã lưu khóa').first().waitFor();
    await p.getByRole('button', { name: /^Chi phí AI/ }).click(); await p.getByText('Đây là số app tự đếm').waitFor(); await p.getByText('Chưa có lần nào').waitFor(); await p.shot('cost-offline'); await p.close();
  });
  await test('menu: keyboard, choosing, clicking beside it', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Cài đặt' }).click(); const b = p.getByRole('button', { name: /^Giữ chữ/ }); await b.scrollIntoViewIfNeeded(); await b.click(); await p.locator('.menu').waitFor(); await p.waitForTimeout(200); await p.shot('menu-settings');
    const m = await p.locator('.menu').boundingBox(); assert(m.y >= 0 && m.y + m.height <= p.viewportSize().height && m.x >= 0 && m.x + m.width <= p.viewportSize().width, JSON.stringify(m));
    await p.keyboard.press('Home'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Enter'); await p.waitForTimeout(80); assert.deepEqual((await p.calls('set')).at(-1).patch, { text_days: 30 }); assert.equal((await b.textContent()).trim(), '30 ngày');
    await b.click(); await p.mouse.click(5, 100); assert.equal(await p.locator('.menu').count(), 0); assert.equal((await p.calls('set')).length, 1); await p.close();
  });
  await test('settings: updates', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Cài đặt' }).click(); await p.getByText('Tự cập nhật').click();
    assert.deepEqual((await p.calls('set')).at(-1), { patch: { auto_update: false } });
    await p.locator('#up').scrollIntoViewIfNeeded(); await p.shot('update-idle');
    await p.getByRole('button', { name: 'Kiểm tra' }).click(); await p.getByText('Có bản 0.2.0').waitFor(); await p.shot('update-found');
    await p.getByRole('button', { name: 'Cập nhật' }).click(); await p.getByText('42%').waitFor(); await p.shot('update-loading');
    await p.getByRole('button', { name: /Quay lại/ }).click(); await p.getByRole('button', { name: 'Cài đặt, có bản mới' }).waitFor(); await p.shot('update-dot');
    await p.getByRole('button', { name: 'Cài đặt, có bản mới' }).click(); await p.getByText('42%').waitFor(); await p.shot('update-top'); await p.close();
  });
  await test('settings: new shortcut', async () => {
    const p = await open(); await p.getByRole('button', { name: 'Cài đặt' }).click(); await p.getByText('Giữ để nói').waitFor(); await p.shot('settings');
    await p.getByText('Giữ để nói').click(); await p.waitForTimeout(100); assert.deepEqual((await p.calls('set'))[0].patch.binds.hold, ['F9']);
    await p.locator('.grow').evaluate(e => { e.scrollTop = 1e6; }); await p.shot('settings-end'); await p.close();
  });
  await test('first run', async () => {
    const p = await open('index.html?first'); await p.shot('welcome-lang'); await p.getByRole('button', { name: 'Tiếng Việt, tải 37 MB' }).click(); await p.getByText('42%').waitFor(); await p.shot('welcome-loading'); await p.getByText('Hôm nay trời đẹp').waitFor(); await p.shot('welcome'); const k = await p.locator('#talk button').boundingBox();
    await p.mouse.move(180, k.y + 90); await p.mouse.down(); await p.waitForTimeout(300); await p.shot('welcome-on'); await p.mouse.up(); await p.getByText('Bắt đầu dùng').waitFor(); await p.shot('welcome-done');
    await p.getByText('Bắt đầu dùng').click(); await p.locator('.nav').waitFor(); assert.deepEqual((await p.calls('set'))[0].patch, { welcomed: true }); await p.close();
  });
  await test('phone', async () => {
    const p = await open('index.html?first&os=android', { width: 412, height: 860 }); await p.getByRole('button', { name: 'Tiếng Anh, có sẵn' }).click(); await p.waitForTimeout(100); await p.shot('phone-perms'); await p.evaluate(() => window.__emit('perms', { mic: true, access: true })); await p.waitForTimeout(100); await p.shot('phone-welcome'); await p.getByText('Bỏ qua').click(); await p.locator('.nav').waitFor(); await p.shot('phone-home'); await p.close();
  });
  await test('dock: every state, size follows', async () => {
    const p = await open('dock.html', { width: 400, height: 260 }); await p.evaluate(() => { document.documentElement.style.background = '#8896a8'; window.__emit('dock', { out: true, edge: 'bottom' }); }); await p.waitForTimeout(250);
    const st = async (name, v) => { await p.evaluate(v => window.__emit('state', v), v); await p.waitForTimeout(80); await p.shot('dock-' + name); const s = (await p.calls('dock')).filter(d => d.what === 'size').at(-1), r = await p.locator('#box').evaluate(e => { const r = e.getBoundingClientRect(); return [Math.ceil(r.width), Math.ceil(r.height)]; }); assert.deepEqual([s.x, s.y], r); };
    await p.shot('dock-idle'); await st('on', { phase: 'listening', app: 'Slack' });
    await p.evaluate(() => { for (let i = 0; i < 18; i++) window.__emit('level', Math.abs(Math.sin(i)) * .12); });
    await st('free', { phase: 'listening', free: true }); await p.getByRole('button', { name: 'Dừng và dán' }).click(); assert.equal((await p.calls('talk')).at(-1).what, 'stop');
    await st('writing', { phase: 'writing' }); await st('done', { phase: 'done', words: 12 }); await p.getByText('Hoàn tác').click(); assert.equal((await p.calls('undo')).length, 1);
    await st('error', { phase: 'error', text: 'Không nghe thấy tiếng.', mic: true });
    await st('loose', { phase: 'loose', item: 5, words: 20, why: 'Bạn đã chuyển sang app khác', text: 'Mai mình họp lúc 3 giờ nhé, nhớ mang file báo cáo để cả nhóm xem trước khi chốt.' });
    await p.getByText('Dán vào đây').click(); assert.deepEqual((await p.calls('paste'))[0], { id: 5 });
    await p.getByText('Sao chép').click(); assert.equal((await p.calls('copy'))[0].id, 5); await p.waitForTimeout(1300); assert.equal(await p.locator('.pane').count(), 0);
    // a drag must not count as a click
    const g = await p.locator('.idle').boundingBox(), before = (await p.calls('talk')).length; await p.mouse.move(g.x + 9, g.y + 9); await p.mouse.down(); await p.mouse.move(g.x + 60, g.y + 30, { steps: 4 }); await p.mouse.up();
    const d = (await p.calls('dock')).map(x => x.what); assert(d.includes('drag') && d.includes('drop')); assert.equal((await p.calls('talk')).length, before); await p.close();
  });
  await test('dock: measured right from a window that is far too small', async () => {
    const p = await open('dock.html', { width: 78, height: 60 }); await p.evaluate(() => window.__emit('dock', { out: true, edge: 'bottom' })); await p.waitForTimeout(250);
    for (const v of [{ phase: 'error', text: 'Chưa nghe ra đoạn này.' }, { phase: 'error', text: 'Không nghe thấy tiếng.', mic: true }, { phase: 'listening', free: true }, { phase: 'loose', item: 5, why: 'Bạn đã chuyển sang app khác', text: 'Mai mình họp lúc 3 giờ nhé.' }]) {
      await p.setViewportSize({ width: 78, height: 60 }); await p.evaluate(v => window.__emit('state', v), v); await p.waitForTimeout(60);
      const s = (await p.calls('dock')).filter(d => d.what === 'size').at(-1); assert.equal(s.dpr, 1);
      await p.setViewportSize({ width: s.x, height: s.y }); await p.waitForTimeout(60);
      // every shadow has to end inside the window
      const cut = await p.evaluate(() => [...document.querySelectorAll('.k,.pane')].filter(e => { const r = e.getBoundingClientRect(); return getComputedStyle(e).boxShadow.split(/,(?![^(]*\))/).filter(s => !s.includes('inset')).some(s => { const [x, y, b, g] = s.match(/-?[\d.]+px/g).map(parseFloat); return r.right + x + b + g > innerWidth + .5 || r.left + x - b - g < -.5 || r.top + y - b - g < -.5 || r.bottom + y + b + g > innerHeight + .5; }); }).map(e => e.textContent));
      assert.deepEqual(cut, []); await p.shot('dock-tight');
    }
    await p.close();
  });
  await test('the window is asked to grow when Windows enlarges the page', async () => {
    const p = await open('index.html', { width: 365, height: 626 }); assert.deepEqual((await p.calls('window'))[0], { what: 'fit', dpr: 1 }); await p.close();
    const q = await open('index.html', { width: 420, height: 720 }); assert.equal((await q.calls('window')).length, 0); await q.close();
  });
  await test('no page errors', async () => assert.deepEqual(errors, []));
  await b.close(); srv.close();
})();
