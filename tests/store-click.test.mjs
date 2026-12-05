import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
const script=readFileSync(new URL('../src/store-click.js',import.meta.url),'utf8');
function setup(url,{frame=false,bridge=true}={}){
 class Element{constructor(text=''){this.textContent=text;this.attrs={}}matches(){return true}getAttribute(k){return this.attrs[k]??null}hasAttribute(k){return k in this.attrs}}
 let listener,posted=[];const document={addEventListener:(type,fn,capture)=>{assert.equal(type,'click');assert.equal(capture,true);listener=fn}};
 const location={href:url}, window={};window.top=frame?{}:window;if(bridge)window.chrome={webview:{postMessage:(m)=>posted.push(m)}};
 vm.runInNewContext(script,{window,document,location,Element,URL});
 function click(text,{trusted=true,disabled=false}={}){let stopped=false;const el=new Element(text);if(disabled)el.attrs['aria-disabled']='true';listener?.({isTrusted:trusted,composedPath:()=>[el],preventDefault(){stopped=true},stopImmediatePropagation(){}});return stopped}
 return {click,posted};
}
const id='omghfjlpggmjjaagoclmmobgdodcjboh';
for(const label of ['Добавить в Chrome','Add to Chrome','Установить']){const x=setup('https://chromewebstore.google.com/detail/browsec/'+id+'?hl=ru');assert.equal(x.click(label),true);assert.deepEqual(x.posted,['questnet-store:install']);}
for(const url of ['https://evil.example/detail/browsec/'+id,'http://chromewebstore.google.com/detail/browsec/'+id,'https://chromewebstore.google.com/category/extensions','https://chromewebstore.google.com/detail/browsec/invalid','https://chromewebstore.google.com.evil.example/detail/browsec/'+id]){const x=setup(url);assert.equal(x.click('Add to Chrome'),false);assert.equal(x.posted.length,0)}
let x=setup('https://chromewebstore.google.com/detail/browsec/'+id);assert.equal(x.click('Add to Chrome',{trusted:false}),false);assert.equal(x.click('Add to Chrome',{disabled:true}),false);assert.equal(x.click('Remove from Chrome'),false);
x=setup('https://chromewebstore.google.com/detail/browsec/'+id,{frame:true});assert.equal(x.click('Add to Chrome'),false);
x=setup('https://chromewebstore.google.com/detail/browsec/'+id,{bridge:false});assert.equal(x.click('Add to Chrome'),false);
console.log('Store click: official item, trusted enabled button, origin and frame restrictions passed (VM mock)');
