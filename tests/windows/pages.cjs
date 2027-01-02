// Walks through every page of the running app, with its real Rust side, over WebView2's debugging port.
const { chromium } = require('playwright'), assert = require('assert'), fs = require('fs'), out = process.argv[2];
const met = () => JSON.parse(fs.readFileSync(out + '/data/data.json', 'utf8')).meetings[0], sum = l => l.reduce((a, b) => a + b, 0);
(async () => {
  const b = await chromium.connectOverCDP('http://127.0.0.1:9222');
  const p = b.contexts().flatMap(c => c.pages()).find(p => !p.url().includes('dock.html'));
  if (!p) throw new Error('no main page among: ' + b.contexts().flatMap(c => c.pages()).map(p => p.url()).join(', '));
  const errors = []; p.on('pageerror', e => errors.push(String(e)));
  let n = 0;
  const see = async (name, text) => { await p.getByText(text).first().waitFor({ timeout: 8000 }); await p.waitForTimeout(300); await p.screenshot({ path: `${out}/page-${++n}-${name}.png` }); assert.equal(await p.getByText('Có lỗi').count(), 0, name); console.log('ok   page ' + name); };
  const tap = t => p.getByRole('button', { name: t }).first().click();
  await see('home', 'Cảnh sát'); await p.locator('.it .o').first().click(); await see('detail', 'Nhận dạng lại');
  await p.getByRole('button', { name: 'Nhận dạng lại' }).click(); await p.waitForTimeout(2500); assert.equal(await p.locator('textarea').inputValue(), 'Cảnh sát cho biết thi thể này nhân đã ở đó được khoảng một ngày.'); console.log('ok   recognise again');
  // eleven seconds were recorded: it has to take that long, and then stop by itself
  const listen = async () => { const t = Date.now(); await p.getByRole('button', { name: 'Nghe lại' }).click(); await p.getByRole('button', { name: 'Dừng', exact: true }).waitFor(); await p.getByRole('button', { name: 'Nghe lại' }).waitFor({ timeout: 25000 }); assert.deepEqual(await p.locator('.toast').allTextContents(), []); const s = (Date.now() - t) / 1000; assert(s > 9 && s < 15, `it played for ${s} s`); };
  await tap(/Quay lại/);
  // a file from elsewhere, first the small key beside the big one
  await p.locator('#bring').click(); await p.locator('.bub').first().waitFor({ timeout: 60000 }); await see('file', 'Cảnh sát'); assert(met().file && met().title === 'vi' && met().secs > 4 && !met().busy, JSON.stringify(met()).slice(0, 300));
  assert.deepEqual(fs.readdirSync(out + '/data/audio').filter(f => f.startsWith('m')), [`m${met().id}.opus`]); assert(met().audio); console.log('ok   an M4A file becomes text and leaves only a small copy to play'); await tap(/Quay lại/); await see('file-listed', 'Ghi cuộc họp'); await p.locator('.nav button').nth(0).click(); await see('home-again', 'Cảnh sát');
  await tap('Mở toàn bộ lịch sử'); await p.locator('#find').fill('canh sat'); await p.waitForTimeout(400); assert.equal(await p.locator('.it').count(), 1); console.log('ok   search without accents');
  await tap(/Quay lại/); await tap('Thống kê'); await see('stats', 'từ bạn đã nói'); await tap(/Quay lại/);
  await tap('Cài đặt'); await see('settings', 'Giữ bản ghi âm');
  await tap(/^Giữ chữ/); await p.getByRole('option', { name: '1 năm' }).click(); await p.locator('.veil').waitFor({ state: 'detached' }); await p.getByRole('button', { name: 'Giữ chữ: 1 năm' }).click(); await p.getByRole('option', { name: 'Mãi mãi' }).click(); await p.getByRole('button', { name: 'Giữ chữ: Mãi mãi' }).waitFor(); console.log('ok   the menus choose');
  await tap('Kiểm tra'); await p.locator('#up').getByText(/Bản mới nhất|Có bản|GitHub đang bận/).waitFor({ timeout: 35000 }); console.log('ok   asks GitHub for a new version: ' + (await p.locator('#up .sub').textContent())); await tap(/Quay lại/);
  await tap('Cài đặt'); await tap(/^Ngôn ngữ nói/); await see('languages', 'Đang dùng'); await tap('Tải Tiếng Hàn'); await p.getByRole('button', { name: 'Bỏ Tiếng Hàn' }).waitFor({ timeout: 60000 }); console.log('ok   fetches Korean');
  assert(require('fs').existsSync(out + '/data/models/ko.tzf')); await tap('Bỏ Tiếng Hàn'); await p.locator('[data-code=ko] button').click(); await p.getByRole('button', { name: 'Tải Tiếng Hàn' }).waitFor(); assert(!require('fs').existsSync(out + '/data/models/ko.tzf')); console.log('ok   removes it again'); await tap(/Quay lại/); await tap(/Quay lại/);
  await p.locator('.nav button').nth(1).click(); await see('notes', 'Lưu ghi chú'); await tap('Cuộc họp'); await see('meetings', 'Ghi cuộc họp');
  // an online meeting; the other side is a recording that is played back meanwhile, so this proves both: it can be heard, and what the computer plays is recorded
  await p.getByText('Ghi cuộc họp').click(); await p.getByText('Bấm để dừng').waitFor(); await see('meeting-runs', 'Ghi micro của bạn và mọi tiếng');
  await p.locator('.nav button').nth(0).click(); await p.locator('.it .o').first().click(); await listen(); console.log('ok   play the recording'); await tap(/Quay lại/);
  await p.locator('.nav button').nth(1).click(); await tap('Cuộc họp'); await p.getByText('Bấm để dừng').click(); await p.waitForTimeout(500);
  await p.locator('ul li button').first().click(); await p.getByText('Bạn nói').waitFor({ timeout: 30000 }); await see('meeting-sum', 'Bên kia nói'); await tap('Lời thoại'); await see('meeting', 'Cảnh sát'); await tap(/Quay lại/);
  console.log(`     you ${sum(met().me).toFixed(1)} s, the computer ${sum(met().them).toFixed(1)} s: ${met().lines.map(l => (l.me ? 'you: ' : 'computer: ') + l.text).join(' | ')}`);
  assert(sum(met().me) > 1 && sum(met().them) > 1 && !met().room, 'both sides are in the meeting'); console.log('ok   an online meeting has both sides, and the recording was really heard');
  const time = async () => (await p.locator('.seek').getAttribute('aria-valuetext')).split(':').reduce((a, b) => a * 60 + +b, 0), hold = p.getByRole('button', { name: 'Tạm dừng' }), all = met().secs;
  await p.locator('ul li button').first().click(); await tap('Nghe lại'); await hold.waitFor(); await p.waitForTimeout(3000); await hold.click(); const at = await time(); assert(at >= 1 && at <= 4, `after 3 s it stands at ${at}`); await p.waitForTimeout(700); assert.equal(await time(), at);
  const t0 = Date.now(); await tap('Nghe lại'); for (let i = 0; i < 40 && await time() === at; i++) await p.waitForTimeout(100); assert(await time() === at + 1, 'it goes on from there'); await see('meeting-plays', 'Bên kia nói'); await hold.waitFor({ state: 'detached', timeout: 60000 }); const took = (Date.now() - t0) / 1000; assert(Math.abs(took - (all - at)) < 3, `the rest of ${all} s from ${at} took ${took} s`); assert.equal(await time(), 0); assert.deepEqual(await p.locator('.toast').allTextContents(), []); console.log('ok   a meeting plays, pauses, goes on and ends');
  await tap('Lời thoại'); await p.getByRole('button', { name: /^Nghe từ/ }).first().click(); await p.locator('.bub.now').waitFor(); await see('meeting-line-plays', 'Cảnh sát'); await hold.click(); await tap(/Quay lại/);
  // the small copy of the file from before is played into a new meeting, so it has to be good enough to be understood. One voice only: in the meeting above two speak at once
  await p.getByText('Ghi cuộc họp').click(); await p.getByText('Bấm để dừng').waitFor(); await p.locator('ul li button', { hasText: /^vi/ }).click(); await tap('Nghe lại'); await hold.waitFor(); await hold.waitFor({ state: 'detached', timeout: 20000 }); await tap(/Quay lại/); await p.getByText('Bấm để dừng').click(); await p.waitForTimeout(500);
  await p.locator('ul li button').first().click(); await p.getByText('Bạn nói').waitFor({ timeout: 30000 }); await tap(/Quay lại/); const again = met().lines.filter(l => !l.me).map(l => l.text).join(' '); console.log(`     heard again: ${again}`); // every word; the full stop depends on how long it was quiet before the meeting was stopped
  assert.equal(again.replace(/[.,]/g, ''), 'Cảnh sát cho biết thi thể này nhân đã ở đó được khoảng một ngày'); console.log('ok   what is played again is what was said');
  await tap('Gặp trực tiếp'); await see('meetings-in-person', 'Chỉ ghi qua micro'); await p.getByText('Ghi cuộc họp').click(); await p.getByText('Bấm để dừng').waitFor(); await p.waitForTimeout(6000); await p.getByText('Bấm để dừng').click(); await p.waitForTimeout(500);
  await p.locator('ul li button').first().click(); await tap('Lời thoại'); await p.locator('.bub').first().waitFor({ timeout: 30000 }); await see('meeting-in-person', 'Cảnh sát'); assert(met().room && !sum(met().them)); assert.equal(await p.getByText('Bên kia').count(), 0); console.log('ok   a meeting in person has no sides'); await tap(/Quay lại/);
  await p.locator('.nav button').nth(2).click(); await p.getByPlaceholder('đíp loi').fill('thi thể'); await p.getByPlaceholder('deploy').fill('THI THỂ'); await tap('Thêm từ'); await see('words', 'THI THỂ'); await p.locator('.row .ib').click();
  await p.locator('.nav button').nth(3).click(); await see('tidy', 'Tự xuống dòng'); await p.locator('.nav button').nth(0).click(); await tap('Cài đặt'); await tap(/^AI/); await p.locator('.mrow').first().waitFor({ timeout: 20000 }); await see('ai', 'Đáng tiền');
  console.log('     first models: ' + (await p.locator('.mrow').evaluateAll(l => l.slice(0, 5).map(e => e.innerText.replace(/\n/g, ' ')))).join(' | '));
  assert.equal(await p.locator('.sw').isChecked(), false); console.log('ok   AI is off');
  await p.locator('#key').fill('sk-made-up'); await p.locator('#key').blur(); await p.getByRole('button', { name: 'Xóa khóa' }).waitFor(); assert(!fs.readFileSync(out + '/data/key').includes('sk-made-up')); await tap('Xóa khóa'); await p.getByRole('button', { name: 'Xóa khóa' }).waitFor({ state: 'detached' }); assert(!fs.existsSync(out + '/data/key')); console.log('ok   a key is kept encrypted, and forgotten');
  await tap('Gói Claude'); await see('ai-claude', /Claude Code (đã sẵn sàng|chưa đăng nhập)|chưa cài Claude Code/); await tap('Gói Codex'); await see('ai-codex', /Codex (đã sẵn sàng|chưa đăng nhập)|chưa cài Codex/); await tap('API'); await tap(/Quay lại/); await tap(/Quay lại/);
  // from here on the app is in English
  await tap('Cài đặt'); await tap(/^Ngôn ngữ app/); await p.getByRole('option', { name: 'English' }).click(); await see('settings-english', 'Keep recordings'); await tap(/^Back/); await see('home-english', 'Hold to talk');
  await p.locator('.nav button').nth(3).click(); await tap('Templates'); await see('templates-english', 'Polish the text');
  const dock = b.contexts().flatMap(c => c.pages()).find(p => p.url().includes('dock.html')); await dock.getByRole('button', { name: /^Click to talk/ }).waitFor({ state: 'attached' }); console.log('ok   the app and its button changed to English at once');
  await p.locator('.nav button').nth(0).click(); await p.waitForTimeout(300); assert.deepEqual(errors, []);
  await p.getByRole('button', { name: 'Close the window' }).click().catch(() => {}); await dock.waitForTimeout(800); assert(p.isClosed()); console.log('ok   the window closes');
  await b.close();
})().catch(e => { console.log('FAIL pages: ' + e.message.slice(0, 600)); process.exit(1); });
