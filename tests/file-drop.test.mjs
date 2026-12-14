import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {JSDOM} from 'jsdom';

// The handler is configured separately for every site WebView. A Chromium/jsdom
// test cannot detect WebView2's native COM interception, so guard the builder.
const rust=await readFile(new URL('../src-tauri/src/commands.rs',import.meta.url),'utf8');
const builder=rust.slice(rust.indexOf('let builder = WebviewBuilder::new(label(id)'),rust.indexOf('let view = win.add_child(builder'));
assert.match(builder,/\.disable_drag_drop_handler\(\)/);
assert.doesNotMatch(builder,/\.user_agent\(/); // Keep WebView2's actual user agent/client hints.
assert.match(builder,/\.on_navigation\(\|url\| matches!\(url\.scheme\(\), "https" \| "http"\)\)/);
assert.doesNotMatch(builder,/\.on_drag_drop_event\(/);

const html=await readFile(new URL('./file-drop-fixture.html',import.meta.url),'utf8');
const dom=new JSDOM(html,{runScripts:'dangerously'});const {window:w}=dom, d=w.document;
const zone=d.querySelector('#drop');
let enter=new w.Event('dragenter',{bubbles:true,cancelable:true});zone.dispatchEvent(enter);
assert.ok(enter.defaultPrevented);assert.ok(zone.classList.contains('active'));
let over=new w.Event('dragover',{bubbles:true,cancelable:true});zone.dispatchEvent(over);assert.ok(over.defaultPrevented);
const drop=new w.Event('drop',{bubbles:true,cancelable:true});Object.defineProperty(drop,'dataTransfer',{value:{files:[new w.File(['shader'],'shader.zip'),new w.File(['x'],'<x>.txt')]}});zone.dispatchEvent(drop);
assert.ok(drop.defaultPrevented);assert.equal(zone.classList.contains('active'),false);
assert.equal(d.querySelector('#status').textContent,'Выбрано файлов: 2');
assert.deepEqual([...d.querySelectorAll('#files li')].map(x=>x.textContent),['shader.zip — 6 байт','<x>.txt — 1 байт']);
assert.equal(d.querySelector('#files x'),null); // filenames are rendered as text
console.log('File drop: native-handler configuration and local fixture passed (native WebView2 not tested)');
dom.window.close();
