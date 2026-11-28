import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
import { JSDOM } from 'jsdom';
const html = await readFile(new URL('../src/index.html', import.meta.url), 'utf8');
const config=JSON.parse(await readFile(new URL('../src-tauri/tauri.conf.json',import.meta.url),'utf8'));
const capability=JSON.parse(await readFile(new URL('../src-tauri/capabilities/default.json',import.meta.url),'utf8'));
assert.equal(config.app.windows[0].decorations,false);
assert.equal(config.app.windows[0].resizable,true);
for(const permission of ['core:window:allow-minimize','core:window:allow-toggle-maximize','core:window:allow-close','core:window:allow-start-dragging'])assert.ok(capability.permissions.includes(permission));
assert.deepEqual(capability.webviews,['main']);
const dom = new JSDOM(html, { url: 'http://tauri.localhost', pretendToBeVisual: true });
const { window } = dom;
globalThis.window = window; globalThis.document = window.document;
let systemLight=false,systemThemeCallback=null;
globalThis.matchMedia = () => ({ matches:systemLight,addEventListener:(event,callback)=>{if(event==='change')systemThemeCallback=callback} });
const localeEn = JSON.parse(await readFile(new URL('../src/locales/en.json', import.meta.url),'utf8'));
globalThis.fetch = async url => ({ ok:true, json:async()=>localeEn });
const events = new Map(), calls = [], settings = new Map(); let vault=[], maximized=false, pipResult='none'; const windowCalls=[];
settings.set('quickLinks',[
 {name:'YouTube',url:'https://youtube.com/'},{name:'Google',url:'https://google.com/'},{name:'Gmail',url:'https://mail.google.com/'},{name:'GitHub',url:'https://github.com/'},
 {name:'Custom',url:'https://custom.example/',icon:'data:image/png;base64,AA=='},{name:'Insecure',url:'http://insecure.example/'}
]);
window.__TAURI__ = {
  window: { getCurrentWindow: () => ({
    minimize:async()=>{windowCalls.push('minimize')},
    toggleMaximize:async()=>{windowCalls.push('toggleMaximize');maximized=!maximized},
    isMaximized:async()=>maximized,
    close:async()=>{windowCalls.push('close')}
  }) },
  core: { invoke: async (command, args={}) => {
    calls.push({ command, args });
    if (command === 'get_setting') return settings.get(args.key) ?? null;
    if (command === 'set_setting') { settings.set(args.key, args.value); return; }
    if (command === 'ai_has_key') return false;
    if (command === 'video_pip') return args.action==='exit'?'exited':pipResult;
    if (command === 'resolve_address') return /^https?:\/\//.test(args.input)?args.input:'https://example.com/';
    if (command === 'vault_list') return vault;
    if (command === 'vault_add') { vault=[{id:'123',url:args.url,username:args.username}]; return vault; }
    if (command === 'vault_reveal') return 'test-secret';
    if (command === 'get_tab_usage') return {bytes:100000000,cpu:3,tabs:[{id:2,bytes:50000000,cpu:2}]};
    return null;
  } },
  event: { listen: async (name, callback) => { events.set(name,callback); return () => events.delete(name); } },
};
await import('../src/app.js');
const settle = () => new Promise(resolve => setTimeout(resolve, 10));
await settle();
assert.equal(document.querySelectorAll('.tab').length, 1);
assert.equal(document.querySelector('#tabs').nextElementSibling,document.querySelector('#add-tab'));
assert.equal(document.querySelector('#add-tab').parentElement.id,'tabs-track');
assert.equal(document.querySelector('.tabsbar').getAttribute('data-tauri-drag-region'),'deep');
assert.equal(document.querySelector('.window-controls').getAttribute('data-tauri-drag-region'),'false');
document.querySelector('#window-minimize').click();await settle();
assert.ok(windowCalls.includes('minimize'));
document.querySelector('#window-maximize').click();await settle();
assert.equal(document.querySelector('#window-maximize').classList.contains('maximized'),true);
assert.equal(document.querySelector('#window-maximize').getAttribute('aria-label'),'Восстановить размер');
document.querySelector('#window-maximize').click();await settle();
assert.equal(document.querySelector('#window-maximize').classList.contains('maximized'),false);
document.querySelector('#window-close').click();await settle();
assert.ok(windowCalls.includes('close'));

assert.match(document.querySelector('.home h1').textContent, /Добро пожаловать в QuestNet/);
assert.equal(document.querySelector('.hero-logo--dark').getAttribute('src'),'assets/hero-logo-dark.png');
assert.equal(document.querySelector('.hero-logo--light').getAttribute('src'),'assets/hero-logo-light.png');
assert.equal(document.querySelector('.brand').getAttribute('src'),'logo.png');
assert.ok(document.querySelector('.home-gx'));
assert.equal(document.querySelector('#sidebar').hidden,true);
assert.equal(document.querySelector('#account-button'),null);
assert.equal(document.querySelector('#home-account'),null);
assert.ok([...document.querySelectorAll('#quick-sidebar img')].some(i=>i.getAttribute('src').includes('youtube.png')));
assert.ok([...document.querySelectorAll('#quick-sidebar img')].some(i=>i.getAttribute('src').includes('google.png')));
assert.equal([...document.querySelectorAll('#quick-sidebar button')].find(b=>b.title==='Custom').querySelector('img').getAttribute('src'),'data:image/png;base64,AA==');
assert.equal([...document.querySelectorAll('#quick-sidebar button')].find(b=>b.title==='Insecure').textContent,'I');

assert.ok([...document.querySelectorAll('#tiles img')].length>=4);
document.querySelector('.tile-add').click(); await settle();
assert.equal(document.querySelector('#quick-overlay').hidden,false);
const quick=document.querySelector('#quick-form');quick.elements.name.value='Example';quick.elements.url.value='https://example.com/';
quick.dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
assert.ok(settings.get('quickLinks').some(item=>item.name==='Example'));
assert.equal(document.querySelector('#quick-overlay').hidden,true);
let exampleButton=[...document.querySelectorAll('#quick-sidebar button')].find(b=>b.title==='Example');
assert.equal(exampleButton.querySelector('img').getAttribute('src'),'https://example.com/favicon.ico');
assert.equal(exampleButton.querySelector('img').referrerPolicy,'no-referrer');
exampleButton.querySelector('img').dispatchEvent(new window.Event('error'));
assert.equal(exampleButton.textContent,'E');
for(let i=0;i<10;i++){
 document.querySelector('.tile-add').click();await settle();const f=document.querySelector('#quick-form');f.elements.name.value='Site '+i;f.elements.url.value='https://site'+i+'.example/';f.dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
}
assert.equal(document.querySelectorAll('#quick-sidebar button').length,17);
assert.ok([...document.querySelectorAll('#quick-sidebar img')].some(i=>i.getAttribute('src')==='https://site9.example/favicon.ico'));


const toolbar = document.querySelector('.addressbar .toolbar-actions');
assert.deepEqual([...toolbar.querySelectorAll('[data-page]')].map(b=>b.dataset.page), ['history','vault','downloads','extensions','ai','settings']);
assert.equal(document.querySelector('#sidebar [data-page="downloads"]'), null);
assert.equal(document.querySelector('#sidebar [data-page="extensions"]'), null);
for (const id of ['downloads','extensions']) {
  toolbar.querySelector(`[data-page="${id}"]`).click(); await settle();
  assert.match(document.querySelector('.section h2').textContent,id==='downloads'?/Загрузки/:/Расширения/);
  assert.equal(document.querySelector('#page').hidden,false);
  assert.ok(document.querySelector('#page .home'));
  assert.equal(document.querySelector('#panel-host').hidden,false);
}
toolbar.querySelector('[data-page="vault"]').click();await settle();
const vaultForm=document.querySelector('.vault-form');vaultForm.querySelector('[type=url]').value='https://example.org/';vaultForm.querySelector('[type=password]').value='test-secret';vaultForm.querySelectorAll('input')[1].value='Alice';vaultForm.dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
assert.ok(document.querySelector('#panel-body').textContent.includes('Alice'));
assert.equal(JSON.stringify([...settings.values()]).includes('test-secret'),false);
[...document.querySelectorAll('button')].find(b=>b.textContent==='Показать пароль').click();await settle();assert.equal(document.querySelector('.vault-secret').value,'test-secret');
[...document.querySelectorAll('button')].find(b=>b.textContent==='Скрыть пароль').click();await settle();assert.equal(document.querySelector('.vault-secret'),null);
document.querySelector('[data-page="home"]').click(); await settle();

document.querySelector('[data-page="ai"]').click(); await settle();
assert.match(document.querySelector('#panel-body').textContent, /API-ключ OpenAI/);
[...document.querySelectorAll('button')].find(b=>b.textContent==='Продолжить без ключа').click(); await settle();
const chatInput = document.querySelector('.chat-form input'); chatInput.value = 'Привет!';
document.querySelector('.chat-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true})); await settle();
assert.match(document.querySelector('.chat-messages').textContent, /Привет/);
assert.equal(calls.some(c => c.command === 'ai_chat'), false);
document.querySelector('#add-tab').click(); await settle();
assert.equal(document.querySelectorAll('.tab').length, 2);
assert.equal(document.querySelector('#tabs').nextElementSibling,document.querySelector('#add-tab'));
assert.equal(document.querySelector('#tabs').children.length,2);
assert.ok(document.querySelector('#add-tab').isConnected);
const address = document.querySelector('#address'); address.value = 'example.com';
document.querySelector('#address-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true})); await settle();
assert.ok(calls.some(c => c.command==='new_tab' && c.args.url==='https://example.com/'));
document.querySelector('#bookmark').click(); await settle();
assert.equal(settings.get('bookmarks')[0].url, 'https://example.com/');
events.get('site-fullscreen')({payload:{id:2,enabled:true}});await settle();
assert.equal(document.body.classList.contains('site-fullscreen'),true);
assert.ok(calls.some(c=>c.command==='set_site_fullscreen'&&c.args.id===2&&c.args.enabled===true));
events.get('site-fullscreen')({payload:{id:2,enabled:false}});await settle();
assert.equal(document.body.classList.contains('site-fullscreen'),false);
assert.ok(calls.some(c=>c.command==='set_site_fullscreen'&&c.args.id===2&&c.args.enabled===false));
events.get('site-fullscreen')({payload:{id:999,enabled:true}});await settle();
assert.equal(document.body.classList.contains('site-fullscreen'),false);
pipResult='started';
const countBefore=calls.length;
document.querySelectorAll('.tab .tab-name')[0].click();await settle();
assert.ok(calls.slice(countBefore).some(c=>c.command==='video_pip'&&c.args.id===2&&c.args.action==='enter'));
document.querySelectorAll('.tab .tab-name')[1].click();await settle();
assert.ok(calls.slice(countBefore).some(c=>c.command==='video_pip'&&c.args.id===2&&c.args.action==='exit'));
events.get('questnet-window-focus')({payload:false});await settle();
assert.ok(calls.slice(countBefore).filter(c=>c.command==='video_pip'&&c.args.action==='enter').length>=2);
events.get('questnet-window-focus')({payload:true});await settle();
assert.ok(calls.slice(countBefore).filter(c=>c.command==='video_pip'&&c.args.action==='exit').length>=2);
document.querySelector('#video-pip').click();await settle();
assert.equal(calls.filter(c=>c.command==='video_pip').at(-1).args.action,'enter');
events.get('mini-player-closed')({payload:2});await settle();
document.querySelector('#video-pip').click();await settle();
assert.equal(calls.filter(c=>c.command==='video_pip').at(-1).args.action,'enter');
document.querySelector('#video-pip').click();await settle();
assert.equal(calls.filter(c=>c.command==='video_pip').at(-1).args.action,'exit');
events.get('tab-title')({payload:{id:2,title:'Example Domain'}});
assert.match(document.querySelector('.tab.active').textContent,/Example Domain/);
toolbar.querySelector('[data-page="downloads"]').click();await settle();
assert.equal(document.querySelector('#panel-host').hidden,false);
assert.ok(calls.some(c=>c.command==='set_tab_bounds' && c.args.id===2));
assert.equal(calls.filter(c=>c.command==='show_tab').at(-1).args.id,2);
document.querySelector('#panel-close').click();await settle();
assert.equal(document.querySelector('#panel-host').hidden,true);
assert.equal(document.querySelector('#page').hidden,true);
assert.equal(calls.filter(c=>c.command==='show_tab').at(-1).args.id,2);

document.querySelector('[data-page="settings"]').click(); await settle();
const themeButtons=[...document.querySelectorAll('.theme-choice')];
themeButtons.find(b=>b.textContent==='Светлая').click();await settle();assert.equal(document.body.classList.contains('light'),true);
themeButtons.find(b=>b.textContent==='Системная').click();await settle();assert.equal(document.body.classList.contains('light'),false);
systemLight=true;systemThemeCallback();await settle();assert.equal(document.body.classList.contains('light'),true);
systemLight=false;systemThemeCallback();await settle();assert.equal(document.body.classList.contains('light'),false);
const languageSelect = [...document.querySelectorAll('select')].find(s=>[...s.options].some(o=>o.value==='en'));
assert.ok(languageSelect); languageSelect.value='en'; languageSelect.dispatchEvent(new window.Event('change',{bubbles:true})); await settle();
assert.equal(document.documentElement.lang,'en');
assert.equal(document.querySelector('#window-minimize').getAttribute('aria-label'),localeEn['Свернуть']);
assert.equal(document.querySelector('#window-maximize').getAttribute('aria-label'),localeEn['Развернуть']);
assert.equal(settings.get('settings').language,'en');
assert.equal(settings.get('settings').region,'RU');
assert.equal(document.querySelector('[data-page="settings"]').title,'Settings');
assert.equal(toolbar.querySelector('[data-page="downloads"]').getAttribute('aria-label'),'Downloads');
assert.equal(toolbar.querySelector('[data-page="extensions"]').getAttribute('aria-label'),'Extensions');
assert.match(document.querySelector('.section h2').textContent,/Settings/);
document.querySelector('#gx-toggle').click(); await settle();
assert.equal(document.querySelector('#gx-panel').hidden,false);
document.querySelector('[data-page="hot"]').click(); await settle();
assert.match(document.querySelector('.section').textContent,/Hot Tabs Killer/);
assert.ok(calls.some(c=>c.command==='get_tab_usage'));
assert.match(document.querySelector('.section').textContent,/Example Domain/);
assert.equal(calls.some(c=>c.command.startsWith('account_')),false);
console.log('Shell: mock UI and pinned-site tests passed (native WebView not tested)'); dom.window.close();
