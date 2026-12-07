// Only intercept a real user click on an official Store extension detail page.
// The native bridge derives the extension ID from the sender URL and always asks for consent.
(() => {
 'use strict';
 if(window.top!==window)return;
 function item(){
  try {const u=new URL(location.href), p=u.pathname.split('/').filter(Boolean);
   const detail=u.hostname==='chromewebstore.google.com'?p.length>=2&&p[0]==='detail':u.hostname==='chrome.google.com'&&p.length>=3&&p[0]==='webstore'&&p[1]==='detail';
   return u.protocol==='https:'&&!u.username&&!u.password&&!u.port&&detail&&/^[a-p]{32}$/.test(p.at(-1)||'');
  }catch{return false}
 }
 const labels=new Set(['add to chrome','add to chromium','install','добавить в chrome','добавить в chromium','установить']);
 document.addEventListener('click',e=>{
  if(!e.isTrusted||!item()||!window.chrome?.webview?.postMessage)return;
  const control=e.composedPath().find(n=>n instanceof Element&&n.matches('button,[role="button"],a'));
  if(!control||control.hasAttribute('disabled')||control.getAttribute('aria-disabled')==='true')return;
  const label=(control.getAttribute('aria-label')||control.textContent||'').trim().replace(/\s+/g,' ').toLowerCase();
  if(!labels.has(label))return;
  e.preventDefault();e.stopImmediatePropagation();window.chrome.webview.postMessage('questnet-store:install');
 },true);
})();
