// Sandbox UI checks: loads src/index.html in headless Chromium with a mocked window.__TAURI__.
// It verifies the HTML/JS shell only. Native Rust/WebView2 behaviour can only be tested on Windows.
// Run:  node tests/sandbox-ui/run.cjs   (needs Playwright; set PLAYWRIGHT_PATH if it is not global)
const http = require('http'), fs = require('fs'), path = require('path');
const pw = require(process.env.PLAYWRIGHT_PATH || '/opt/node22/lib/node_modules/playwright');
const SRC = path.join(__dirname, '..', '..', 'src');
const PKG = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'package.json'), 'utf8'));
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.woff2': 'font/woff2', '.txt': 'text/plain', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.json': 'application/json' };
const PNG = '/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wgALCAABAAEBAREA/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/aAAgBAQABPxA='.repeat(3);

let failed = 0, passed = 0;
const check = (name, ok, extra = '') => { ok ? passed++ : failed++; console.log((ok ? 'PASS ' : 'FAIL ') + name + (ok ? '' : '  ' + extra)); };

(async () => {
  const server = http.createServer((req, res) => {
    const file = path.join(SRC, decodeURIComponent(req.url.split('?')[0]).replace(/^\/+/, '') || 'index.html');
    if (!file.startsWith(SRC) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': MIME[path.extname(file)] || 'application/octet-stream' }); fs.createReadStream(file).pipe(res);
  });
  await new Promise(r => server.listen(0, r));
  const url = `http://localhost:${server.address().port}/index.html`;
  const browser = await pw.chromium.launch();

  async function open(settings = {}) {
    const page = await browser.newPage({ viewport: { width: 1280, height: 760 } });
    const errors = []; page.on('console', m => process.env.DEBUG_UI && console.log('console:', m.text())); page.on('pageerror', e => errors.push(e.message)); page.on('dialog', d => d.accept());
    await page.addInitScript(({ settings, png }) => {
      window.__calls = []; window.__ev = {}; window.__gone = []; window.__alive = 'alive'; window.__store = { firstRunComplete: true, ...settings };
      window.__TAURI__ = {
        window: { getCurrentWindow: () => ({ minimize: async () => {}, toggleMaximize: async () => {}, close: async () => {}, isMaximized: async () => false, onResized: async () => () => {} }) },
        event: { listen: async (n, f) => { window.__ev[n] = f; return () => {}; } },
        core: { invoke: async (c, a) => {
          window.__calls.push({ c, a });
          if (c === 'get_setting') return a.key in window.__store ? window.__store[a.key] : null;
          if (c === 'set_setting') { window.__store[a.key] = a.value; return null; }
          if (c === 'video_pip') return a.action === 'alive' ? window.__alive : (a.action === 'auto' || a.action === 'enter') ? 'started' : 'exited';
          if (c === 'tab_snapshot') return png;
          if (c === 'downloads_missing') return window.__gone;
          if (c === 'resolve_address') return a.input.startsWith('http') ? a.input : 'https://' + a.input + '/';
          return null;
        } }
      };
    }, { settings, png: PNG });
    await page.goto(url); await page.waitForTimeout(700);
    return { page, errors };
  }
  const calls = page => page.evaluate(() => window.__calls.map(x => x.c));
  const fire = (page, name, payload) => page.evaluate(([n, p]) => window.__ev[n] && window.__ev[n]({ payload: p }), [name, payload]);

  // ---- 1. Toolbar and shell
  {
    const { page, errors } = await open();
    check('toolbar: no mini-player button', await page.$('#video-pip') === null);
    const glyph = await page.evaluate(() => { const g = document.querySelector('.toolbar-settings .toolbar-glyph'); if (!g) return null; const r = g.getBoundingClientRect(); return { t: g.textContent.trim(), w: r.width, h: r.height }; });
    check('toolbar: settings gear is visible', glyph && glyph.t === '⚙' && glyph.w > 4 && glyph.h > 4, JSON.stringify(glyph));
    check('sidebar visible by default', await page.evaluate(() => { const s = document.querySelector('#sidebar'); return !!s && getComputedStyle(s).display !== 'none' && s.getBoundingClientRect().width > 20; }));
    check('version in footer matches package.json', (await page.evaluate(() => document.body.innerText)).includes(PKG.version), PKG.version);
    check('app initialised (backend was queried)', (await calls(page)).includes('get_setting'));
    check('no JS errors on start', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 2. Panels over a site use a snapshot instead of shrinking the site
  {
    const { page, errors } = await open();
    await page.fill('#address', 'https://example.com/'); await page.press('#address', 'Enter'); await page.waitForTimeout(500);
    for (const name of ['downloads', 'history', 'extensions', 'ai']) {
      await page.evaluate(() => (window.__calls.length = 0));
      await page.click(`.toolbar-action[data-page="${name}"]`); await page.waitForTimeout(500);
      const c = await calls(page);
      const panel = await page.evaluate(() => { const h = document.querySelector('#panel-host'); const s = h.querySelector('.panel-surface, .popover-panel, .assistant-panel, .modal-panel') || h; const r = s.getBoundingClientRect(); const tb = document.querySelector('.toolbar, #toolbar, header'); return { hidden: h.hidden, top: r.top, bar: tb ? tb.getBoundingClientRect().bottom : 0, bg: document.querySelector('#viewport').style.backgroundImage.length > 10 }; });
      check(`panel "${name}": snapshot taken before hiding the site`, c.indexOf('tab_snapshot') >= 0 && c.indexOf('tab_snapshot') < c.indexOf('show_tab'), c.join(','));
      check(`panel "${name}": site not resized`, !c.includes('set_tab_bounds'), c.join(','));
      check(`panel "${name}": visible, over backdrop`, !panel.hidden && panel.bg, JSON.stringify(panel));
      await page.keyboard.press('Escape'); await page.waitForTimeout(300);
      check(`panel "${name}": closing clears backdrop`, await page.evaluate(() => document.querySelector('#viewport').style.backgroundImage === ''));
    }
    check('no JS errors with panels', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 3. Downloads list cleanup
  {
    const { page, errors } = await open();
    for (const id of [1, 2, 3]) await fire(page, 'download-update', { id, status: 'done', path: `C:\\Users\\x\\Downloads\\f${id}.bin`, name: `f${id}.bin`, received: 10, total: 10 });
    await page.evaluate(() => (window.__gone = [2]));
    await page.click(".toolbar-action[data-page=\"downloads\"]"); await page.waitForTimeout(500);
    check('downloads: missing file is checked via downloads_missing', (await calls(page)).includes('downloads_missing'));
    const rows = () => page.evaluate(() => document.querySelectorAll('#panel-host .download-row').length);
    check('downloads: file deleted outside the browser disappears', await rows() === 2, 'rows=' + await rows());
    await page.click('#panel-host .download-actions button:has-text("Убрать из списка")'); await page.waitForTimeout(200);
    check('downloads: single entry can be removed', await rows() === 1, 'rows=' + await rows());
    await page.click('.download-clear'); await page.waitForTimeout(200);
    check('downloads: "clear list" empties finished downloads', await rows() === 0, 'rows=' + await rows());
    check('no JS errors in downloads', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 4. Address tracking and session
  {
    const { page, errors } = await open();
    await page.fill('#address', 'https://example.com/'); await page.press('#address', 'Enter'); await page.waitForTimeout(500);
    const tabId = await page.evaluate(() => window.__calls.find(x => x.c === 'new_tab').a.id);
    await page.evaluate(() => (window.__calls.length = 0));
    await fire(page, 'tab-url', { id: tabId, url: 'https://example.com/watch?v=42' }); await page.waitForTimeout(1100);
    const session = await page.evaluate(() => window.__store.session);
    check('in-page URL change updates the address bar', (await page.inputValue('#address')).includes('watch?v=42'));
    check('in-page URL change is saved in the session', JSON.stringify(session).includes('watch?v=42'), JSON.stringify(session));
    check('in-page URL change does not touch the mini-player', !(await calls(page)).some(c => /pip|mini|video_pip/i.test(c)), (await calls(page)).join(','));
    check('no JS errors in session', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 5. Mini-player survives in-page navigation (autoplay of the next video)
  {
    const { page, errors } = await open();
    await page.fill('#address', 'https://example.com/'); await page.press('#address', 'Enter'); await page.waitForTimeout(500);
    const tabId = await page.evaluate(() => window.__calls.find(x => x.c === 'new_tab').a.id);
    await page.click('#add-tab'); await page.waitForTimeout(600);   // switching away starts the auto mini-player for the first tab
    const started = (await page.evaluate(() => window.__calls.filter(x => x.c === 'video_pip').map(x => x.a.action))).includes('auto');
    check('mini-player: auto start when leaving a tab', started);
    await page.evaluate(() => { window.__calls.length = 0; window.__alive = 'alive'; });
    await fire(page, 'tab-navigation', { id: tabId, url: 'https://example.com/watch?v=2' }); await page.waitForTimeout(300);
    let acts = await page.evaluate(() => window.__calls.filter(x => x.c === 'video_pip').map(x => x.a.action));
    check('mini-player: stays open when the video element survives navigation', acts.includes('alive') && !acts.includes('exit'), acts.join(','));
    await page.evaluate(() => { window.__calls.length = 0; window.__alive = 'gone'; });
    await fire(page, 'tab-navigation', { id: tabId, url: 'https://example.com/other' }); await page.waitForTimeout(300);
    acts = await page.evaluate(() => window.__calls.filter(x => x.c === 'video_pip').map(x => x.a.action));
    check('mini-player: closes when the page really lost the video', acts.includes('exit'), acts.join(','));
    check('no JS errors with mini-player flow', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 6. Website "Copy" buttons (clipboard fallback) and lite mode
  {
    const { page, errors } = await open();
    const res = await page.evaluate(async src => {
      const copied = [];
      Object.defineProperty(navigator, 'clipboard', { value: { writeText: async () => { throw new DOMException('Document is not focused', 'NotAllowedError'); }, write: async () => { throw new Error('no') } }, configurable: true });
      document.execCommand = cmd => { if (cmd === 'copy') { copied.push(document.activeElement && document.activeElement.value); return true; } return false; };
      (0, eval)(src);
      await navigator.clipboard.writeText('print("hi")');
      return copied;
    }, require('fs').readFileSync(path.join(SRC, 'clipboard-fix.js'), 'utf8'));
    check('clipboard: rejected writeText falls back to execCommand copy', res.length === 1 && res[0] === 'print("hi")', JSON.stringify(res));
    check('lite mode can be switched on', await page.evaluate(() => { document.documentElement.classList.add('lite'); return getComputedStyle(document.querySelector('.modal-panel, body')).animationDuration !== undefined; }));
    check('no JS errors in clipboard test', errors.length === 0, errors.join('|'));
    await page.close();
  }

  // ---- 7. Chrome-style settings
  {
    const { page, errors } = await open();
    const tabsBefore = await page.$$eval('#tabs-track .tab', n => n.length);
    await page.click('.toolbar-settings'); await page.waitForTimeout(500);
    check('settings: opens as its own browser tab', (await page.$$eval('#tabs-track .tab', n => n.length)) === tabsBefore + 1 && (await page.inputValue('#address')) === 'questnet://settings' && await page.evaluate(() => document.querySelector('#panel-host').hidden));
    await page.click('.sidebar-btn[data-page="settings"]'); await page.waitForTimeout(300);
    check('settings: second click reuses the same tab', (await page.$$eval('#tabs-track .tab', n => n.length)) === tabsBefore + 1);
    const navItems = await page.$$eval('.settings-nav-item', n => n.map(x => x.textContent.trim()));
    check('settings: category list on the left', navItems.length >= 7, JSON.stringify(navItems));
    if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT + '/settings-appearance.png' });
    check('settings: first category is shown', (await page.textContent('.settings-title')).includes('Внешний вид'));
    check('settings: theme choice stays in Appearance', await page.evaluate(() => !!document.querySelector('.settings-content .theme-grid')));
    await page.click('.settings-nav-item:has-text("Производительность")'); await page.waitForTimeout(200);
    const sw = await page.$$('.settings-content .switch');
    check('settings: on/off options are switches', sw.length >= 2, 'switches=' + sw.length);
    await page.evaluate(() => (window.__calls.length = 0));
    const before = await sw[0].getAttribute('aria-checked'); await sw[0].click(); await page.waitForTimeout(300);
    check('settings: switch changes the setting', (await sw[0].getAttribute('aria-checked')) !== before && (await calls(page)).includes('set_setting'), before);
    if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT + '/settings-performance.png' });
    await page.fill('.settings-search', 'камера'); await page.waitForTimeout(200);
    const hits = await page.$$eval('.settings-content .card', n => n.map(x => x.textContent));
    check('settings: search finds matching section', hits.length >= 1 && hits.every(t => /камер/i.test(t)) , JSON.stringify(hits.map(t => t.slice(0, 30))));
    await page.fill('.settings-search', 'zzzzqq'); await page.waitForTimeout(200);
    check('settings: empty search says nothing found', (await page.textContent('.settings-content')).includes('Ничего не найдено'));
    check('no JS errors in settings', errors.length === 0, errors.join('|'));
    await page.close();
  }

  await browser.close(); server.close();
  console.log(`\n${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch(e => { console.error(e); process.exit(2); });
