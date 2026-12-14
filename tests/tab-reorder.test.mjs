import { strict as assert } from 'node:assert';
import { readFile } from 'node:fs/promises';
import { JSDOM } from 'jsdom';
const html=await readFile(new URL('../src/index.html',import.meta.url),'utf8');
const dom=new JSDOM(html,{url:'http://tauri.localhost',pretendToBeVisual:true});
const {window}=dom,{document}=window;globalThis.window=window;globalThis.document=document;
let reducedMotion=false;globalThis.matchMedia=query=>({matches:query.includes('prefers-reduced-motion')&&reducedMotion,addEventListener(){}});
const saved=new Map([['firstRunComplete',true],['settings',{autoPip:false}],['session',{active:2,tabs:[
 {id:1,url:null,title:'One'},{id:2,url:'https://example.com/',title:'Two'},{id:3,url:null,title:'Three'},{id:4,url:null,title:'Four'}]}]]);
const calls=[],events=new Map();
window.__TAURI__={window:{getCurrentWindow:()=>({isMaximized:async()=>true,minimize:async()=>{},toggleMaximize:async()=>{},close:async()=>{}})},event:{listen:async(name,fn)=>{events.set(name,fn);return()=>{}}},core:{invoke:async(command,args={})=>{calls.push({command,args});if(command==='get_setting')return saved.get(args.key)??null;if(command==='set_setting'){saved.set(args.key,structuredClone(args.value));return}if(command==='get_tab_usage')return null;if(command==='video_pip')return 'none';return null}}};
await import('../src/app.js');
const settle=()=>new Promise(r=>setTimeout(r,15));await settle();
const track=document.querySelector('#tabs-track'),tabs=document.querySelector('#tabs');
track.getBoundingClientRect=()=>({left:0,right:500,top:0,bottom:35,width:500,height:35});
track.setPointerCapture=()=>{};track.releasePointerCapture=()=>{};
Object.defineProperty(track,'scrollWidth',{value:700,configurable:true});Object.defineProperty(track,'clientWidth',{value:500,configurable:true});
// Layout follows the changing DOM order, just as flex layout does in Chromium.
tabs.getBoundingClientRect=()=>({left:-track.scrollLeft,right:480-track.scrollLeft,width:480,height:28,top:0,bottom:28});
const nativeRect=window.HTMLElement.prototype.getBoundingClientRect;let animations=0;
window.HTMLElement.prototype.getBoundingClientRect=function(){if(this.parentElement===tabs){const x=[...tabs.children].indexOf(this)*120-track.scrollLeft;return {left:x,right:x+100,width:100,height:28,top:0,bottom:28}}return nativeRect.call(this)};
Object.defineProperty(window.HTMLElement.prototype,'offsetLeft',{configurable:true,get(){return this.parentElement===tabs?[...tabs.children].indexOf(this)*120:0}});
Object.defineProperty(window.HTMLElement.prototype,'offsetWidth',{configurable:true,get(){return this.parentElement===tabs?100:0}});
window.HTMLElement.prototype.animate=function(){animations++;return {cancel(){}}};
function setRects(){}
const ids=()=>[...tabs.children].map(n=>Number(n.dataset.tabId));
const tab=id=>tabs.querySelector(`[data-tab-id="${id}"]`);
const emit=(target,type,x,y=15,{button=0,pointerId=1}={})=>{const e=new window.MouseEvent(type,{bubbles:true,cancelable:true,button,buttons:type==='pointerup'?0:1,clientX:x,clientY:y});Object.defineProperties(e,{pointerId:{value:pointerId},pointerType:{value:'mouse'},isPrimary:{value:true}});target.dispatchEvent(e);return e};
assert.equal(tab(1).getAttribute('data-tauri-drag-region'),'false');assert.deepEqual(ids(),[1,2,3,4]);
// Drag an inactive first tab to the end, without activating it or rebuilding a WebView.
setRects();let before=calls.filter(c=>['new_tab','close_tab','show_tab'].includes(c.command)).length;
emit(tab(1).querySelector('.tab-name'),'pointerdown',45);emit(window,'pointermove',470);assert.ok(document.querySelector('.tab-drag-ghost'));assert.ok(tab(1).classList.contains('tab-drag-source'));assert.deepEqual(ids(),[2,3,4,1]);assert.deepEqual(saved.get('session').tabs.map(t=>t.id),[1,2,3,4]);assert.ok(animations>0);const ghost=document.querySelector('.tab-drag-ghost');assert.ok(ghost.querySelector('.tab-name'));assert.equal(ghost.style.left,'400px');assert.equal(ghost.style.top,'0px');
// A page title may arrive and reconstruct the tab nodes while dragging.
events.get('tab-title')({payload:{id:2,title:'Updated'}});setRects();emit(window,'pointermove',470);emit(track,'pointerup',470);
// Browser-generated click after a drag is swallowed, not used to switch tabs.
tab(1).querySelector('.tab-name').dispatchEvent(new window.MouseEvent('click',{bubbles:true,cancelable:true}));await settle();
assert.deepEqual(ids(),[2,3,4,1]);assert.equal(document.querySelector('.tab.active').dataset.tabId,'2');assert.equal(calls.filter(c=>['new_tab','close_tab','show_tab'].includes(c.command)).length,before);assert.deepEqual(saved.get('session').tabs.map(t=>t.id),[2,3,4,1]);assert.equal(saved.get('session').active,2);assert.equal(document.querySelector('.tab-drag-ghost'),null);
// Move the active tab to the right and back left; the active id remains stable.
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',50);emit(window,'pointermove',320);emit(track,'pointerup',320);await settle();assert.deepEqual(ids(),[3,4,2,1]);assert.equal(saved.get('session').active,2);
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',290);emit(window,'pointermove',1);emit(track,'pointerup',1);await settle();assert.deepEqual(ids(),[2,3,4,1]);
// The visual tab remains entirely inside the strip even when the pointer
// wanders outside; a release just one pixel outside cancels, not commits.
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);const previewOrder=ids();assert.notDeepEqual(previewOrder,[2,3,4,1]);
emit(window,'pointermove',900,36);let confined=document.querySelector('.tab-drag-ghost');assert.equal(confined.style.left,'400px');assert.equal(confined.style.top,'0px');assert.ok(confined.classList.contains('invalid'));assert.deepEqual(ids(),previewOrder);
emit(window,'pointerup',260,36);await settle();assert.deepEqual(ids(),[2,3,4,1]);
for(const [x,y] of [[-1,15],[501,15],[260,-1],[260,36]]){setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);emit(window,'pointerup',x,y);await settle();assert.deepEqual(ids(),[2,3,4,1]);}
// Returning to the strip before releasing permits the same drag to complete.
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260,36);assert.ok(document.querySelector('.tab-drag-ghost').classList.contains('invalid'));emit(window,'pointermove',260,15);assert.ok(!document.querySelector('.tab-drag-ghost').classList.contains('invalid'));assert.notDeepEqual(ids(),[2,3,4,1]);emit(window,'pointercancel',260,15);await settle();assert.deepEqual(ids(),[2,3,4,1]);
// Releasing far outside, Escape, pointer cancellation, right-click or close
// buttons must not accidentally change order.
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);emit(window,'pointerup',260,150);await settle();assert.deepEqual(ids(),[2,3,4,1]);
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);document.dispatchEvent(new window.KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}));emit(track,'pointerup',260);await settle();assert.deepEqual(ids(),[2,3,4,1]);
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);emit(window,'pointercancel',260);await settle();assert.deepEqual(ids(),[2,3,4,1]);
setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40,15,{button:2});emit(window,'pointermove',260);emit(window,'pointerup',260);await settle();assert.deepEqual(ids(),[2,3,4,1]);
setRects();emit(tab(3).querySelector('.tab-close'),'pointerdown',150);emit(window,'pointermove',350);emit(window,'pointerup',350);await settle();assert.deepEqual(ids(),[2,3,4,1]);
// Respect the system's reduced-motion preference while still reordering live.
reducedMotion=true;const beforeReduced=animations;setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',260);assert.notDeepEqual(ids(),[2,3,4,1]);assert.equal(animations,beforeReduced);emit(window,'pointercancel',260);await settle();assert.deepEqual(ids(),[2,3,4,1]);reducedMotion=false;
// Edge hover scrolls the tab strip while held, even with a stationary pointer.
track.scrollLeft=0;setRects();emit(tab(2).querySelector('.tab-name'),'pointerdown',40);emit(window,'pointermove',495);await new Promise(r=>setTimeout(r,60));assert.ok(track.scrollLeft>0);emit(window,'pointercancel',495);await settle();
assert.equal(saved.get('session').active,2);assert.deepEqual(saved.get('session').tabs.map(t=>t.id),[2,3,4,1]);
console.log('Tab reorder: strict strip bounds, live preview, FLIP, persistence, cancellation and edge scroll passed (mock UI)');dom.window.close();
