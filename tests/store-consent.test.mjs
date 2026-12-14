import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
import { JSDOM } from 'jsdom';
const html=await readFile(new URL('../src/index.html',import.meta.url),'utf8');
const dom=new JSDOM(html,{url:'http://tauri.localhost',pretendToBeVisual:true});
globalThis.window=dom.window;globalThis.document=dom.window.document;
globalThis.matchMedia=()=>({matches:false,addEventListener(){}});
const calls=[],events=new Map(),settings=new Map([['firstRunComplete',true]]),id='omghfjlpggmjjaagoclmmobgdodcjboh';
window.__TAURI__={window:{getCurrentWindow:()=>({minimize:async()=>{},toggleMaximize:async()=>{},close:async()=>{},isMaximized:async()=>false,unminimize:async()=>{},setFocus:async()=>{}})},event:{listen:async(n,cb)=>{events.set(n,cb);return ()=>{}}},core:{invoke:async(command,args={})=>{
 calls.push({command,args});
 if(command==='get_setting')return settings.get(args.key)??null;
 if(command==='set_setting'){settings.set(args.key,args.value);return}
 if(command==='extension_prepare_store')return {id,name:'Browsec VPN',token:'preview-1',version:'4.1.2',iconData:'data:image/png;base64,iVBORw0KGgo=',permissions:['Обязательное: proxy','Доступ к сайтам: <all_urls>','Необязательное: mysteryPermission']};
 return null;
}}};
await import('../src/app.js');const wait=()=>new Promise(r=>setTimeout(r,35));await wait();
const open=()=>document.querySelector('.toolbar-actions [data-page="extensions"]').click();open();await wait();
async function start(){document.querySelector('#store-extension-id').value=id;document.querySelector('#store-install-button').click();await wait();assert.equal(document.querySelector('#store-consent').hidden,false);assert.equal(document.querySelector('#store-consent-name').textContent,'«Browsec VPN»');assert.match(document.querySelector('#store-consent-permissions').textContent,/<all_urls>/);assert.match(document.querySelector('#store-consent-summary').textContent,/прокси/);assert.match(document.querySelector('#store-consent-summary').textContent,/всех сайтах/);assert.ok(document.querySelector('.chrome').inert);assert.equal(document.querySelector('#store-consent-icon').hidden,false);assert.match(document.querySelector('#store-consent-version').textContent,/4.1.2/);assert.match(document.querySelector('#store-consent-summary').textContent,/Может запрашиваться позже.*mysteryPermission/);}
await start();assert.ok(!calls.some(x=>x.command==='extension_install_store'),'no extraction/installation before consent');
assert.ok(calls.some(x=>x.command==='show_tab'&&x.args.id===null),'site hidden before dialog');
document.querySelector('#store-consent-cancel').click();await wait();assert.ok(calls.some(x=>x.command==='extension_cancel_store'));assert.ok(!calls.some(x=>x.command==='extension_install_store'));assert.equal(document.querySelector('#store-consent').hidden,true);assert.equal(document.querySelector('.chrome').inert,undefined);
await start();document.querySelector('#store-consent-accept').click();await wait();const installed=calls.find(x=>x.command==='extension_install_store');assert.deepEqual(installed.args,{id,token:'preview-1'});assert.equal(document.querySelector('#store-consent').hidden,true);
console.log('Store consent: hide native tab, show permissions, cancel and accept sequencing passed (DOM mock)');dom.window.close();
