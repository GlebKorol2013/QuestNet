import {strict as assert} from 'node:assert';
import {readFile} from 'node:fs/promises';
import {JSDOM} from 'jsdom';
const native=await readFile(new URL('../src-tauri/src/picture_in_picture.rs',import.meta.url),'utf8');
assert.match(native,/\.resizable\(false\)/);assert.match(native,/\.shadow\(false\)/);assert.ok(!native.includes('resize-nw'));assert.match(native,/action=="return".*mini-player-return-requested/);
const request=await readFile(new URL('../src/pip-request.js',import.meta.url),'utf8');
const exit=await readFile(new URL('../src/pip-exit.js',import.meta.url),'utf8');
const dom=new JSDOM('<!doctype html><html><body style="overflow:auto"><header id="header">header</header><main style="transform:scale(1)"><div id="wrapper"><div id="other">other</div><video id="small"></video><video id="big"></video></div></main></body></html>',{runScripts:'outside-only'});
const w=dom.window,d=w.document;
function setup(v,width,height,{paused=false,disabled=false}={}){let isPaused=paused;Object.defineProperties(v,{paused:{get:()=>isPaused,configurable:true},ended:{value:false,configurable:true},readyState:{value:4,configurable:true},videoWidth:{value:width,configurable:true},videoHeight:{value:height,configurable:true},disablePictureInPicture:{value:disabled,configurable:true},duration:{value:120,configurable:true}});v.pause=()=>{isPaused=true;v.dispatchEvent(new w.Event('pause'));};v.play=()=>{isPaused=false;v.dispatchEvent(new w.Event('play'));return Promise.resolve();};v.getBoundingClientRect=()=>({width,height});}
const small=d.querySelector('#small'),big=d.querySelector('#big');setup(small,80,80);setup(big,800,500);big.controls=true;
const messages=[];w.chrome={webview:{postMessage:m=>messages.push(m)}};
let shadow=null;const originalAttach=w.Element.prototype.attachShadow;w.Element.prototype.attachShadow=function(options){shadow=originalAttach.call(this,options);return shadow;};
const run=script=>w.eval(script);
const probe=request.replace('})(false)', '})(true)');assert.equal(await run(probe),'found');assert.equal(big.controls,true);
assert.equal(await run(request),'started');assert.equal(big.controls,false);assert.equal(big.style.getPropertyValue('position'),'fixed');
assert.match(d.head.querySelector('style').textContent,/webkit-scrollbar/);
assert.equal(d.body.style.getPropertyValue('overflow'),'hidden');assert.equal(d.querySelector('#header').style.getPropertyValue('visibility'),'hidden');
assert.equal(d.querySelector('main').style.getPropertyValue('transform'),'none');assert.equal(d.querySelector('main').style.getPropertyValue('overflow'),'hidden');assert.ok(d.querySelector('#questnet-miniplayer-controls'));
const bars=[...shadow.firstChild.children];assert.equal(bars.length,3);
assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='0'&&x.style.getPropertyValue('pointer-events')==='none')); // hidden immediately without hovering
// Hover reveals controls; leaving hides them during playback.
d.dispatchEvent(new w.MouseEvent('mouseenter'));assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='1'));
d.dispatchEvent(new w.MouseEvent('mouseleave'));assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='0'));
d.dispatchEvent(new w.MouseEvent('mousemove'));assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='1'));
const play=shadow.querySelector('button[aria-label="Пауза"]');play.click();assert.equal(big.paused,true);assert.equal(play.getAttribute('aria-label'),'Воспроизвести');d.dispatchEvent(new w.MouseEvent('mouseleave'));assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='1'));play.click();assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='0'));d.dispatchEvent(new w.MouseEvent('mouseleave'));assert.ok(bars.every(x=>x.style.getPropertyValue('opacity')==='0'));d.dispatchEvent(new w.MouseEvent('mousemove'));assert.equal(big.paused,false);
const mute=shadow.querySelector('button[aria-label="Выключить звук"]');mute.click();assert.equal(big.muted,true);
const volume=shadow.querySelector('input[aria-label="Громкость видео"]'),popup=volume.parentElement,box=popup.parentElement;
assert.equal(popup.style.getPropertyValue('opacity'),'0');assert.match(popup.style.getPropertyValue('transition'),/opacity/);
box.dispatchEvent(new w.MouseEvent('mouseenter'));assert.equal(popup.style.getPropertyValue('opacity'),'1');
volume.value='37';volume.dispatchEvent(new w.Event('input'));assert.equal(big.volume,.37);assert.equal(big.muted,false);
big.volume=.62;big.dispatchEvent(new w.Event('volumechange'));assert.equal(volume.value,'62');
mute.click();assert.equal(big.muted,true);assert.equal(volume.value,'0');volume.value='22';volume.dispatchEvent(new w.Event('input'));assert.equal(big.muted,false);assert.equal(big.volume,.22);
box.dispatchEvent(new w.MouseEvent('mouseleave'));assert.equal(popup.style.getPropertyValue('opacity'),'0');
box.dispatchEvent(new w.FocusEvent('focusin',{bubbles:true}));assert.equal(popup.style.getPropertyValue('opacity'),'1');box.dispatchEvent(new w.FocusEvent('focusout',{bubbles:true}));assert.equal(popup.style.getPropertyValue('opacity'),'0');
const seek=shadow.querySelector('input[aria-label="Позиция видео"]');seek.value='500';seek.dispatchEvent(new w.Event('input'));assert.equal(big.currentTime,60);
shadow.querySelector('button[aria-label="Вернуть видео во вкладку"]').click();
const press=(target,x,y)=>target.dispatchEvent(new w.MouseEvent('mousedown',{button:0,bubbles:true,composed:true,clientX:x,clientY:y}));
const surface=shadow.firstChild;press(surface,100,100);press(surface,1,1);press(surface,w.innerWidth-1,1);press(surface,1,w.innerHeight-1);press(surface,w.innerWidth-1,w.innerHeight-1);
press(play,100,100);press(volume,100,100); // controls must not start moving or resizing
assert.deepEqual(messages,['questnet-mini:return','questnet-mini:drag','questnet-mini:drag','questnet-mini:drag','questnet-mini:drag','questnet-mini:drag']);assert.equal(await run(request),'already');assert.equal(await run(exit),'exited');
assert.equal(d.head.querySelector('style'),null);assert.equal(big.controls,true);assert.equal(big.style.getPropertyValue('position'),'');assert.equal(d.body.style.getPropertyValue('overflow'),'auto');
assert.equal(d.querySelector('#header').style.getPropertyValue('visibility'),'');assert.equal(d.querySelector('main').style.getPropertyValue('transform'),'scale(1)');assert.equal(d.querySelector('#questnet-miniplayer-controls'),null);assert.equal(big.style.getPropertyValue('cursor'),'');
press(big,100,100);assert.equal(messages.length,6);
assert.equal(await run(exit),'none');setup(big,800,500,{paused:true});setup(small,80,80,{disabled:true});assert.equal(await run(request),'none');
dom.window.close();console.log('Mini-player: selection, dark controls, bridge and page restoration passed');
