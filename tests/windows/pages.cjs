// Walks through every page of the running app, with its real Rust side, over WebView2's debugging port.
const { chromium } = require('playwright'), assert = require('assert'), out = process.argv[2];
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
  await p.getByRole('button', { name: 'Nghe lại' }).click(); await p.waitForTimeout(1200); assert.deepEqual(await p.locator('.toast').allTextContents(), []); console.log('ok   play the recording');
  await tap(/Quay lại/); await tap('Mở toàn bộ lịch sử'); await p.locator('#find').fill('canh sat'); await p.waitForTimeout(400); assert.equal(await p.locator('.it').count(), 1); console.log('ok   search without accents');
  await tap(/Quay lại/); await tap('Thống kê'); await see('stats', 'từ bạn đã nói'); await tap(/Quay lại/);
  await tap('Cài đặt'); await see('settings', 'Giữ bản ghi âm');
  await tap(/^Giữ chữ/); await p.getByRole('option', { name: '1 năm' }).click(); await p.getByRole('button', { name: 'Giữ chữ: 1 năm' }).click(); await p.getByRole('option', { name: 'Mãi mãi' }).click(); await p.getByRole('button', { name: 'Giữ chữ: Mãi mãi' }).waitFor(); console.log('ok   the menus choose');
  await tap('Kiểm tra'); await p.locator('#up').getByText(/Bản mới nhất|Có bản|GitHub đang bận/).waitFor({ timeout: 35000 }); console.log('ok   asks GitHub for a new version: ' + (await p.locator('#up .sub').textContent())); await tap(/Quay lại/);
  await tap('Cài đặt'); await tap(/^Ngôn ngữ/); await see('languages', 'Đang dùng'); await tap('Tải Tiếng Hàn'); await p.getByRole('button', { name: 'Bỏ Tiếng Hàn' }).waitFor({ timeout: 60000 }); console.log('ok   fetches Korean');
  assert(require('fs').existsSync(out + '/data/models/ko.tzf')); await tap('Bỏ Tiếng Hàn'); await p.locator('[data-code=ko] button').click(); await p.getByRole('button', { name: 'Tải Tiếng Hàn' }).waitFor(); assert(!require('fs').existsSync(out + '/data/models/ko.tzf')); console.log('ok   removes it again'); await tap(/Quay lại/); await tap(/Quay lại/);
  await p.locator('.nav button').nth(1).click(); await see('notes', 'Lưu ghi chú'); await tap('Cuộc họp'); await see('meetings', 'Ghi cuộc họp');
  await p.getByText('Ghi cuộc họp').click(); await p.getByText('Bấm để dừng').waitFor(); await p.waitForTimeout(7000); await p.getByText('Bấm để dừng').click(); await p.waitForTimeout(500);
  await p.locator('ul li button').first().click(); await p.getByText('Bạn nói').waitFor({ timeout: 20000 }); await tap('Lời thoại'); await see('meeting', 'Cảnh sát'); await tap(/Quay lại/);
  await p.locator('.nav button').nth(2).click(); await p.getByPlaceholder('đíp loi').fill('thi thể'); await p.getByPlaceholder('deploy').fill('THI THỂ'); await tap('Thêm từ'); await see('words', 'THI THỂ'); await p.locator('.row .ib').click();
  await p.locator('.nav button').nth(3).click(); await see('tidy', 'Tự xuống dòng'); await tap('AI'); await p.locator('.mrow').first().waitFor({ timeout: 20000 }); await see('ai', 'Đáng tiền');
  console.log('     first models: ' + (await p.locator('.mrow').evaluateAll(l => l.slice(0, 5).map(e => e.innerText.replace(/\n/g, ' ')))).join(' | '));
  assert.equal(await p.locator('.sw').isChecked(), false); console.log('ok   AI is off');
  // the settings of this test belong to somebody who spoke Vietnamese before there was a choice; from here on the app is in English
  await tap('Cài đặt'); await tap(/^Giao diện/); await p.getByRole('option', { name: 'English' }).click(); await see('settings-english', 'Keep recordings'); await tap(/^Back/); await see('home-english', 'Hold to talk');
  await p.locator('.nav button').nth(3).click(); await tap('Templates'); await see('templates-english', 'Polish the text');
  const dock = b.contexts().flatMap(c => c.pages()).find(p => p.url().includes('dock.html')); await dock.getByRole('button', { name: /^Click to talk/ }).waitFor({ state: 'attached' }); console.log('ok   the app and its button changed to English at once');
  await p.locator('.nav button').nth(0).click(); await p.waitForTimeout(300); assert.deepEqual(errors, []);
  await b.close();
})().catch(e => { console.log('FAIL pages: ' + e.message.slice(0, 600)); process.exit(1); });
