// While it listens with larger text chosen in Windows: does each page still fit in its window?
const { chromium } = require('playwright');
(async () => {
  const b = await chromium.connectOverCDP('http://127.0.0.1:9222'); let bad = 0;
  const own = process.argv[2] === 'own';
  for (const p of b.contexts().flatMap(c => c.pages())) {
    const dock = p.url().includes('dock.html');
    if (own) {
      const t = dock || await p.locator('#legend').textContent(), ok = dock || t === 'Press to finish';
      if (!dock) console.log(`${ok ? 'ok  ' : 'FAIL'} two presses work in the app's own window: ${t}`); if (!ok) bad++; continue;
    }
    const s = await p.evaluate(() => { const r = document.getElementById('box')?.getBoundingClientRect(); return { w: innerWidth, h: innerHeight, dpr: devicePixelRatio, box: r && [r.left, r.top, r.right, r.bottom].map(Math.round) }; });
    const ok = dock ? Math.abs(s.w - 440) < 3 && Math.abs(s.h - 360) < 3 && s.box[0] >= -1 && s.box[1] >= -1 && s.box[2] <= s.w + 1 && s.box[3] <= s.h + 1 : Math.abs(s.w - 420) < 4 && Math.abs(s.h - 720) < 4;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${dock ? 'the button' : 'the window'} fits with larger text: ${JSON.stringify(s)}`); if (!ok) bad++;
    if (dock && s.dpr === 1) { bad++; console.log('FAIL Windows did not enlarge the page, so this proves nothing'); }
  }
  await b.close(); process.exit(bad);
})().catch(e => { console.log('FAIL fits: ' + e.message.slice(0, 400)); process.exit(1); });
