import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
import { JSDOM } from 'jsdom';
const html = await readFile(new URL('../src/index.html', import.meta.url), 'utf8');
const config=JSON.parse(await readFile(new URL('../src-tauri/tauri.conf.json',import.meta.url),'utf8'));
const capability=JSON.parse(await readFile(new URL('../src-tauri/capabilities/default.json',import.meta.url),'utf8'));
assert.equal(config.version,'1.3.0');
const nativeCommands=await readFile(new URL('../src-tauri/src/commands.rs',import.meta.url),'utf8');
const nativeZoom=await readFile(new URL('../src-tauri/src/site_zoom.rs',import.meta.url),'utf8');
assert.match(nativeCommands,/\.zoom_hotkeys_enabled\(true\)/);assert.match(nativeZoom,/add_ZoomFactorChanged/);assert.match(nativeCommands,/pub fn set_tab_zoom/);
assert.equal(config.app.windows[0].decorations,false);
assert.equal(config.app.windows[0].maximized,true);
assert.equal(config.app.windows[0].resizable,true);
for(const permission of ['core:window:allow-minimize','core:window:allow-toggle-maximize','core:window:allow-close','core:window:allow-start-dragging','core:window:allow-unminimize','core:window:allow-set-focus'])assert.ok(capability.permissions.includes(permission));
assert.deepEqual(capability.webviews,['main']);
const dom = new JSDOM(html, { url: 'http://tauri.localhost', pretendToBeVisual: true });
const { window } = dom;
globalThis.window = window; globalThis.document = window.document;
let systemLight=false,systemThemeCallback=null;
globalThis.matchMedia = () => ({ matches:systemLight,addEventListener:(event,callback)=>{if(event==='change')systemThemeCallback=callback} });
const localeEn = JSON.parse(await readFile(new URL('../src/locales/en.json', import.meta.url),'utf8'));
globalThis.fetch = async url => ({ ok:true, json:async()=>localeEn });
const events = new Map(), calls = [], settings = new Map(); let vault=[], maximized=false, pipResult='none', pipExitFails=false, deleteFails=false, aiFail=true; const aiKeys=new Map(); const windowCalls=[];
settings.set('settings',{bookmarksBar:true}); // Legacy users may have enabled the removed bar.
settings.set('quickLinks',[
 {name:'YouTube',url:'https://youtube.com/'},{name:'Google',url:'https://google.com/'},{name:'Gmail',url:'https://mail.google.com/'},{name:'GitHub',url:'https://github.com/'},
 {name:'Custom',url:'https://custom.example/',icon:'data:image/png;base64,AA=='},{name:'Insecure',url:'http://insecure.example/'}
]);
window.__TAURI__ = {
  window: { getCurrentWindow: () => ({
    minimize:async()=>{windowCalls.push('minimize')},unminimize:async()=>{windowCalls.push('unminimize')},setFocus:async()=>{windowCalls.push('setFocus')},
    toggleMaximize:async()=>{windowCalls.push('toggleMaximize');maximized=!maximized},
    isMaximized:async()=>maximized,
    close:async()=>{windowCalls.push('close')}
  }) },
  core: { invoke: async (command, args={}) => {
    calls.push({ command, args });
    if (command === 'get_setting') return settings.get(args.key) ?? null;
    if (command === 'set_setting') { settings.set(args.key, args.value); return; }
    if (command === 'ai_has_key') return aiKeys.has(args.provider+'|'+(args.baseUrl||''));
    if (command === 'ai_set_key') { aiKeys.set(args.provider+'|'+(args.baseUrl||''),args.key); return; }
    if (command === 'ai_delete_key') { aiKeys.delete(args.provider+'|'+(args.baseUrl||'')); return; }
    if (command === 'ai_chat') { if(aiFail) throw new Error('Проверьте ключ и оплату'); return 'Тестовый ответ'; }
    if (command === 'download_action' && args.action === 'delete' && deleteFails) throw new Error('Не удалось удалить файл');
    if (command === 'video_pip') {if(args.action==='exit'&&pipExitFails)throw new Error('Не удалось вернуть видео');return args.action==='exit'?'exited':pipResult;}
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
assert.equal(document.querySelector('#bookmarks-bar'),null);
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
// Download actions: ordered open/folder, guarded deletion, failure and disabled states.
const downloadUpdate=events.get('download-update');
downloadUpdate({payload:{id:100,path:'C:\\Users\\user\\Downloads\\test.txt',url:'https://example.com/test.txt',status:'done',received:100,total:100,canResume:false}});
downloadUpdate({payload:{id:101,path:'C:\\Users\\user\\Downloads\\partial.bin',status:'downloading',received:5,total:100,canResume:false}});
toolbar.querySelector('[data-page="downloads"]').click();await settle();
let rows=[...document.querySelectorAll('.download-row')];assert.equal(rows.length,2);
let pending=rows.find(r=>r.textContent.includes('partial.bin')),finished=rows.find(r=>r.textContent.includes('test.txt'));
// Download progress is proportional and alerts are transition-based, not one per update.
const ring=toolbar.querySelector('.download-ring');assert.equal(ring.hidden,false);assert.equal(ring.querySelector('.ring-value').style.strokeDashoffset,'95');
assert.match(document.querySelector('#download-notice-text').textContent,/Загрузка началась.*partial.bin/);
assert.equal(pending.querySelector('.download-drag'),null);
// Dragging the completed filename invokes only the opaque download ID, never an arbitrary path.
const file=finished.querySelector('.download-drag');assert.ok(file);
file.dispatchEvent(new window.MouseEvent('pointerdown',{bubbles:true,cancelable:true,button:0,buttons:1,clientX:20,clientY:20}));
window.dispatchEvent(new window.MouseEvent('pointermove',{bubbles:true,cancelable:true,buttons:1,clientX:31,clientY:20}));await settle();
assert.ok(calls.some(c=>c.command==='download_drag'&&c.args.id===100&&Object.keys(c.args).length===1));
window.dispatchEvent(new window.MouseEvent('pointerup',{bubbles:true,button:0}));
assert.equal(pending.querySelector('.download-delete').disabled,true);assert.equal([...pending.querySelectorAll('.download-actions button')].find(b=>b.textContent==='Открыть файл').disabled,true);
let actions=[...finished.querySelectorAll('.download-actions button')];assert.deepEqual(actions.map(b=>b.textContent),['Открыть файл','Открыть папку']);
actions[0].click();await settle();actions[1].click();await settle();
assert.ok(calls.some(c=>c.command==='download_action'&&c.args.id===100&&c.args.action==='open'));
assert.ok(calls.some(c=>c.command==='download_action'&&c.args.id===100&&c.args.action==='folder'));
let confirmations=[];window.confirm=message=>{confirmations.push(message);return false};finished.querySelector('.download-delete').click();await settle();
assert.equal(confirmations.length,1);assert.ok(confirmations[0].includes('test.txt'));assert.match(confirmations[0],/Удалить файл навсегда/);assert.match(confirmations[0],/без перемещения в корзину/);assert.ok(!calls.some(c=>c.command==='download_action'&&c.args.action==='delete'));
window.confirm=()=>true;deleteFails=true;finished.querySelector('.download-delete').click();await settle();
finished=[...document.querySelectorAll('.download-row')].find(r=>r.textContent.includes('test.txt'));assert.equal(finished.querySelector('.download-delete').disabled,false);assert.match(document.querySelector('#toast').textContent,/Не удалось удалить/);
deleteFails=false;finished.querySelector('.download-delete').click();await settle();
finished=[...document.querySelectorAll('.download-row')].find(r=>r.textContent.includes('test.txt'));assert.match(finished.textContent,/Файл удалён/);assert.equal(finished.querySelector('.download-delete').disabled,true);assert.ok([...finished.querySelectorAll('.download-actions button')].every(b=>b.disabled));
// A late WebView update must not re-enable actions for a file already deleted.
downloadUpdate({payload:{id:100,path:'C:\\Users\\user\\Downloads\\test.txt',status:'done',received:100,total:100,canResume:false}});await new Promise(r=>setTimeout(r,180));
finished=[...document.querySelectorAll('.download-row')].find(r=>r.textContent.includes('test.txt'));assert.match(finished.textContent,/Файл удалён/);assert.equal(finished.querySelector('.download-delete').disabled,true);
downloadUpdate({payload:{id:102,path:'C:\\Users\\user\\Downloads\\moved.zip',status:'done',received:10,total:10}});await new Promise(r=>setTimeout(r,180));
assert.match(document.querySelector('#download-notice-text').textContent,/Загрузка завершена.*moved.zip/);
events.get('download-drag-finished')({payload:{id:102,sourceMissing:true}});await settle();
let moved=[...document.querySelectorAll('.download-row')].find(r=>r.textContent.includes('moved.zip'));assert.match(moved.textContent,/Файл перемещён или недоступен/);assert.equal(moved.querySelector('.download-drag'),null);assert.ok([...moved.querySelectorAll('.download-actions button')].every(b=>b.disabled));
toolbar.querySelector('[data-page="vault"]').click();await settle();
const vaultForm=document.querySelector('.vault-form');vaultForm.querySelector('[type=url]').value='https://example.org/';vaultForm.querySelector('[type=password]').value='test-secret';vaultForm.querySelectorAll('input')[1].value='Alice';vaultForm.dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
assert.ok(document.querySelector('#panel-body').textContent.includes('Alice'));
assert.equal(JSON.stringify([...settings.values()]).includes('test-secret'),false);
[...document.querySelectorAll('button')].find(b=>b.textContent==='Показать пароль').click();await settle();assert.equal(document.querySelector('.vault-secret').value,'test-secret');
[...document.querySelectorAll('button')].find(b=>b.textContent==='Скрыть пароль').click();await settle();assert.equal(document.querySelector('.vault-secret'),null);
document.querySelector('[data-page="home"]').click(); await settle();

document.querySelector('[data-page="ai"]').click(); await settle();
assert.equal(document.querySelector('.ai-provider').value,'openai');
assert.equal(document.querySelector('.ai-key').placeholder,'API-ключ OpenAI');
[...document.querySelectorAll('button')].find(b=>b.textContent==='Продолжить без ключа').click(); await settle();
const chatInput = document.querySelector('.chat-form input'); chatInput.value = 'Привет!';
document.querySelector('.chat-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true})); await settle();
assert.match(document.querySelector('.chat-messages').textContent, /Привет/);
assert.equal(calls.some(c => c.command === 'ai_chat'), false);
// Provider selection, retained key, in-chat failures and successful retries.
[...document.querySelectorAll('button')].find(b=>b.textContent==='Изменить режим или ключ').click();await settle();
const provider=document.querySelector('.ai-provider');provider.value='gemini';provider.dispatchEvent(new window.Event('change',{bubbles:true}));await settle();
assert.equal(document.querySelector('.ai-model').value,'gemini-3.5-flash');
document.querySelector('.ai-key').value='test-key';
[...document.querySelectorAll('button')].find(b=>b.textContent==='Сохранить и открыть чат').click();await settle();
assert.equal(aiKeys.get('gemini|'),'test-key');assert.equal(settings.get('settings').ai.provider,'gemini');
assert.equal(JSON.stringify([...settings.values()]).includes('test-key'),false);
async function sendAI(text){const f=document.querySelector('.chat-form');f.querySelector('input').value=text;f.dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle()}
await sendAI('Первый запрос');await sendAI('Второй запрос');
let bubbles=[...document.querySelectorAll('.chat-messages .bubble')];assert.ok(bubbles.some(x=>x.textContent==='Первый запрос'));assert.ok(bubbles.some(x=>x.textContent==='Второй запрос'));assert.equal(bubbles.filter(x=>x.classList.contains('error')).length,2);assert.equal(aiKeys.get('gemini|'),'test-key');
let apiCalls=calls.filter(c=>c.command==='ai_chat');assert.equal(apiCalls.at(-1).args.provider,'gemini');assert.equal(apiCalls.at(-1).args.model,'gemini-3.5-flash');assert.ok(apiCalls.at(-1).args.messages.every(x=>x.role!=='error'));
aiFail=false;await sendAI('Третий запрос');assert.match(document.querySelector('.chat-messages').textContent,/Тестовый ответ/);
[...document.querySelectorAll('button')].find(b=>b.textContent==='Изменить режим или ключ').click();await settle();
let custom=document.querySelector('.ai-provider');custom.value='custom';custom.dispatchEvent(new window.Event('change',{bubbles:true}));await settle();
assert.equal(document.querySelector('.ai-base-url').parentElement.hidden,false);document.querySelector('.ai-base-url').value='https://api.example.com/v1';document.querySelector('.ai-model').value='vendor/model';document.querySelector('.ai-key').value='custom-key';
[...document.querySelectorAll('button')].find(b=>b.textContent==='Сохранить и открыть чат').click();await settle();await sendAI('Проверка своего API');
let lastAI=calls.filter(c=>c.command==='ai_chat').at(-1);assert.equal(lastAI.args.baseUrl,'https://api.example.com/v1');assert.equal(lastAI.args.model,'vendor/model');assert.equal(aiKeys.get('gemini|'),'test-key');

document.querySelector('#add-tab').click(); await settle();
assert.equal(document.querySelectorAll('.tab').length, 2);
assert.equal(document.querySelector('#tabs').nextElementSibling,document.querySelector('#add-tab'));
assert.equal(document.querySelector('#tabs').children.length,2);
assert.ok(document.querySelector('#add-tab').isConnected);
const address = document.querySelector('#address'); address.value = 'example.com';
document.querySelector('#address-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true})); await settle();
assert.ok(calls.some(c => c.command==='new_tab' && c.args.url==='https://example.com/'));
// The controls operate on the active child WebView only; native WebView2
// sends tab-zoom for Ctrl+wheel and updates the displayed percentage.
assert.equal(document.querySelector('#site-zoom').hidden,false);assert.equal(document.querySelector('#zoom-reset').textContent,'100%');
document.querySelector('#zoom-in').click();await settle();assert.deepEqual(calls.filter(c=>c.command==='set_tab_zoom').at(-1).args,{id:2,factor:1.1});assert.equal(document.querySelector('#zoom-reset').textContent,'110%');
events.get('tab-zoom')({payload:{id:2,factor:1.25}});assert.equal(document.querySelector('#zoom-reset').textContent,'125%');
events.get('tab-zoom')({payload:{id:2,factor:5}});assert.equal(document.querySelector('#zoom-in').disabled,true);events.get('tab-zoom')({payload:{id:2,factor:.25}});assert.equal(document.querySelector('#zoom-out').disabled,true);events.get('tab-zoom')({payload:{id:2,factor:1.25}});

document.querySelector('#zoom-out').click();await settle();assert.deepEqual(calls.filter(c=>c.command==='set_tab_zoom').at(-1).args,{id:2,factor:1.1});
document.querySelector('#zoom-reset').click();await settle();assert.equal(document.querySelector('#zoom-reset').textContent,'100%');
const wheel=new window.WheelEvent('wheel',{bubbles:true,cancelable:true,ctrlKey:true,deltaY:-100});document.querySelector('.addressbar').dispatchEvent(wheel);await settle();assert.equal(wheel.defaultPrevented,true);assert.deepEqual(calls.filter(c=>c.command==='set_tab_zoom').at(-1).args,{id:2,factor:1.1});
const normalWheel=new window.WheelEvent('wheel',{bubbles:true,cancelable:true,deltaY:100});document.querySelector('.addressbar').dispatchEvent(normalWheel);assert.equal(normalWheel.defaultPrevented,false);
document.querySelectorAll('.tab .tab-name')[0].click();await settle();assert.equal(document.querySelector('#site-zoom').hidden,true);
document.querySelectorAll('.tab .tab-name')[1].click();await settle();assert.equal(document.querySelector('#site-zoom').hidden,false);assert.equal(document.querySelector('#zoom-reset').textContent,'110%');
// Two simultaneous site tabs keep separate factors and native events are
// routed by tab id, even while a different tab is active.
document.querySelector('#add-tab').click();await settle();document.querySelector('#address').value='https://different.example/';document.querySelector('#address-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
assert.equal(document.querySelector('#zoom-reset').textContent,'100%');events.get('tab-zoom')({payload:{id:2,factor:1.5}});assert.equal(document.querySelector('#zoom-reset').textContent,'100%');
document.querySelector('#zoom-in').click();await settle();assert.deepEqual(calls.filter(c=>c.command==='set_tab_zoom').at(-1).args,{id:3,factor:1.1});
document.querySelectorAll('.tab .tab-close')[2].click();await settle();assert.equal(document.querySelectorAll('.tab').length,2);assert.equal(document.querySelector('#zoom-reset').textContent,'150%');


document.querySelector('#bookmark').click(); await settle();
assert.equal(settings.get('bookmarks')[0].url, 'https://example.com/');
document.querySelector('[data-page="bookmarks"]').click();await settle();assert.match(document.querySelector('#panel-body').textContent,/example.com/);document.querySelector('#panel-close').click();await settle();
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
const beforeFocus=calls.filter(c=>c.command==='video_pip').length;
events.get('questnet-window-focus')({payload:false});await settle();
events.get('questnet-window-focus')({payload:true});await settle();
assert.equal(calls.filter(c=>c.command==='video_pip').length,beforeFocus);
document.querySelector('#window-minimize').click();await settle();assert.equal(calls.filter(c=>c.command==='video_pip').length,beforeFocus); // no auto PiP on minimizing
// Detached tab 2 must be selected again on the arrow, not the home tab.
document.querySelectorAll('.tab .tab-name')[0].click();await settle();
assert.equal(document.querySelector('.tab.active').dataset.tabId,'1');
const beforeReturn=calls.length;events.get('mini-player-return-requested')({payload:2});await settle();
assert.equal(document.querySelector('.tab.active').dataset.tabId,'2');
assert.equal(calls.filter(c=>c.command==='show_tab').at(-1).args.id,2);
assert.ok(calls.slice(beforeReturn).some(c=>c.command==='video_pip'&&c.args.id===2&&c.args.action==='exit'));
assert.ok(!calls.slice(beforeReturn).some(c=>c.command==='video_pip'&&c.args.action==='enter'));
assert.deepEqual(windowCalls.slice(-2),['unminimize','setFocus']);
const beforeStale=calls.length;events.get('mini-player-return-requested')({payload:999});await settle();assert.equal(calls.length,beforeStale);
// Returning while a different site is active must not detach that site.
document.querySelectorAll('.tab .tab-name')[0].click();await settle();
document.querySelector('#address').value='https://second.example/';document.querySelector('#address-form').dispatchEvent(new window.Event('submit',{bubbles:true,cancelable:true}));await settle();
assert.equal(document.querySelector('.tab.active').dataset.tabId,'1');
pipExitFails=true;const focusBeforeFailure=windowCalls.length;events.get('mini-player-return-requested')({payload:2});await settle();
assert.equal(document.querySelector('.tab.active').dataset.tabId,'1');assert.equal(windowCalls.length,focusBeforeFailure);assert.match(document.querySelector('#toast').textContent,/Не удалось вернуть видео/);
pipExitFails=false;const beforeReturnFromSite=calls.length;events.get('mini-player-return-requested')({payload:2});await settle();
assert.equal(document.querySelector('.tab.active').dataset.tabId,'2');assert.equal(calls.filter(c=>c.command==='show_tab').at(-1).args.id,2);
assert.ok(!calls.slice(beforeReturnFromSite).some(c=>c.command==='video_pip'&&c.args.action==='enter'));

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
assert.equal(toolbar.querySelector('[data-page="downloads"]').getAttribute('aria-label'),'Downloads · 5%');
assert.equal(toolbar.querySelector('[data-page="extensions"]').getAttribute('aria-label'),'Extensions');
// Unknown sizes produce an indeterminate ring; multiple known sizes are byte-weighted.
downloadUpdate({payload:{id:103,path:'C:\\download.bin',status:'downloading',received:10,total:-1}});assert.equal(ring.classList.contains('indeterminate'),true);
downloadUpdate({payload:{id:103,path:'C:\\download.bin',status:'downloading',received:50,total:100}});assert.equal(ring.classList.contains('indeterminate'),false);assert.equal(ring.querySelector('.ring-value').style.strokeDashoffset,'72');
downloadUpdate({payload:{id:101,path:'C:\\partial.bin',status:'done',received:100,total:100}});downloadUpdate({payload:{id:103,path:'C:\\download.bin',status:'done',received:100,total:100}});assert.equal(ring.hidden,true);
assert.match(document.querySelector('.section h2').textContent,/Settings/);
assert.ok(!document.querySelector('#panel-body').textContent.includes(localeEn['Панель закладок']));
document.querySelector('#gx-toggle').click(); await settle();
assert.equal(document.querySelector('#gx-panel').hidden,false);
document.querySelector('[data-page="hot"]').click(); await settle();
assert.match(document.querySelector('.section').textContent,/Hot Tabs Killer/);
assert.ok(calls.some(c=>c.command==='get_tab_usage'));
assert.match(document.querySelector('.section').textContent,/Example Domain/);
assert.equal(calls.some(c=>c.command.startsWith('account_')),false);
console.log('Shell: mock UI and pinned-site tests passed (native WebView not tested)'); dom.window.close();
