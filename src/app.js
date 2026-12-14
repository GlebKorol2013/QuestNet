import { reply as botReply } from './questai-bot.mjs';
let translations = {};
const supportedLanguages = [['ru','Русский'],['en','English'],['de','Deutsch'],['fr','Français'],['es','Español'],['pt','Português'],['it','Italiano'],['pl','Polski'],['tr','Türkçe'],['uk','Українська'],['kk','Қазақша'],['be','Беларуская'],['zh-CN','简体中文'],['ja','日本語'],['ko','한국어'],['ar','العربية'],['hi','हिन्दी'],['he','עברית']];
const t = text => translations[text] ?? text;
async function loadLocale(language){if(!supportedLanguages.some(([code])=>code===language))language='ru';if(language==='ru'){translations={};}else{const response=await fetch('./locales/'+encodeURIComponent(language)+'.json');if(!response.ok)throw Error('Не удалось загрузить язык интерфейса');translations=await response.json()}document.documentElement.lang=language;document.documentElement.dir=['ar','he'].includes(language)?'rtl':'ltr';applyStaticLanguage();setMaximizedLabel(windowMaximized)}
function applyStaticLanguage(){document.querySelectorAll('[data-i18n-text]').forEach(node=>node.textContent=t(node.dataset.i18nText));document.querySelectorAll('[data-i18n-title]').forEach(node=>node.title=t(node.dataset.i18nTitle));document.querySelectorAll('[data-i18n-placeholder]').forEach(node=>node.placeholder=t(node.dataset.i18nPlaceholder));document.querySelectorAll('[data-i18n-aria]').forEach(node=>node.setAttribute('aria-label',t(node.dataset.i18nAria)))}
const tauri = window.__TAURI__;
const invoke = (name,args={}) => tauri.core.invoke(name,args);
const $ = s => document.querySelector(s);
let appWindow=null, windowMaximized=false;
function setMaximizedLabel(maximized){windowMaximized=!!maximized;const button=$('#window-maximize');if(!button)return;const key=windowMaximized?'Восстановить размер':'Развернуть';button.classList.toggle('maximized',windowMaximized);button.dataset.i18nTitle=key;button.dataset.i18nAria=key;button.title=t(key);button.setAttribute('aria-label',t(key));}
async function refreshWindowState(){if(!appWindow)return;try{setMaximizedLabel(await appWindow.isMaximized())}catch(error){showError(error)}}
function setupWindowControls(){appWindow=tauri.window.getCurrentWindow();$('#window-minimize').addEventListener('click',async()=>{try{await appWindow.minimize()}catch(e){showError(e)}});$('#window-maximize').addEventListener('click',async()=>{try{await appWindow.toggleMaximize();await refreshWindowState()}catch(error){showError(error)}});$('#window-close').addEventListener('click',()=>appWindow.close().catch(showError));refreshWindowState();}

const state = {
  tabs:[{id:1,url:null,title:t("Новая вкладка"),created:false}], active:1, nextId:2,
  page:'home', panelReturnPage:'home', settings:{language:'ru',theme:'dark',accent:'#ff2a2a',search:'yandex',region:'RU',zoom:1,fontSize:14,sidebar:true,freezeInactive:false,autoPip:true,camera:'ask',microphone:'ask',geolocation:'ask',notifications:'ask',doNotDisturb:false,forceDark:false,suggestions:false,translator:'google',translationTarget:'ru',gxEnabled:false,ramLimit:4096,cpuLimit:100,wallpaper:null},
  bookmarks:[], history:[], quickLinks:[], vault:[], vaultError:'', downloads:[], extensions:[], extensionsLoaded:false, extensionError:'', metrics:null, metricsError:'', metricsBusy:false, aiMessages:[], aiMode:null, hasKey:false, aiBusy:false, tutorialStep:0,
};
const deletingDownloads=new Set(), deletedDownloads=new Set(), unavailableDownloads=new Set();
const elements = {tabs:$('#tabs'), page:$('#page'), address:$('#address'), viewport:$('#viewport')};
const regions = {
 RU:['Россия','ru-RU','Europe/Moscow','RUB'], US:['США','en-US','America/New_York','USD'], GB:['Великобритания','en-GB','Europe/London','GBP'],
 DE:['Германия','de-DE','Europe/Berlin','EUR'], FR:['Франция','fr-FR','Europe/Paris','EUR'], ES:['Испания','es-ES','Europe/Madrid','EUR'],
 IT:['Италия','it-IT','Europe/Rome','EUR'], PL:['Польша','pl-PL','Europe/Warsaw','PLN'], TR:['Турция','tr-TR','Europe/Istanbul','TRY'],
 UA:['Украина','uk-UA','Europe/Kyiv','UAH'], KZ:['Казахстан','kk-KZ','Asia/Almaty','KZT'], BY:['Беларусь','be-BY','Europe/Minsk','BYN'],
 CN:['Китай','zh-CN','Asia/Shanghai','CNY'], JP:['Япония','ja-JP','Asia/Tokyo','JPY'], KR:['Корея','ko-KR','Asia/Seoul','KRW'],
 AE:['ОАЭ','ar-AE','Asia/Dubai','AED'], IN:['Индия','hi-IN','Asia/Kolkata','INR'], BR:['Бразилия','pt-BR','America/Sao_Paulo','BRL']
};
function updateClock(){if(document.hidden)return;const clock=$('#home-clock'),date=$('#home-date');if(!clock||!date)return;const [,locale,timeZone]=regions[state.settings.region]||regions.RU;const now=new Date();clock.textContent=new Intl.DateTimeFormat(locale,{hour:'2-digit',minute:'2-digit',second:'2-digit',timeZone}).format(now);date.textContent=new Intl.DateTimeFormat(locale,{weekday:'long',day:'numeric',month:'long',timeZone}).format(now);const hour=Number(new Intl.DateTimeFormat('en-GB',{hour:'2-digit',hourCycle:'h23',timeZone}).format(now));const greeting=hour<6?'Доброй ночи':hour<12?'Доброе утро':hour<18?'Добрый день':'Добрый вечер';$('#home-greeting').textContent=t(greeting)+' 👋'}
function activeTab(){return state.tabs.find(t=>t.id===state.active)}
const zoomSteps=[.25,.33,.5,.67,.75,.8,.9,1,1.1,1.25,1.5,1.75,2,2.5,3,4,5];
const defaultZoom=()=>{const n=Number(state.settings.zoom);return Number.isFinite(n)&&n>=.5&&n<=3?n:1};
function tabZoom(tab){return Number.isFinite(tab?.zoom)&&tab.zoom>0?tab.zoom:defaultZoom()}
function renderZoom(){const tab=activeTab(),group=$('#site-zoom');if(!group)return;group.hidden=!(tab?.created&&state.page==='site');if(group.hidden)return;const value=tabZoom(tab);$('#zoom-reset').textContent=Math.round(value*100)+'%';$('#zoom-out').disabled=value<=zoomSteps[0]+.001;$('#zoom-in').disabled=value>=zoomSteps.at(-1)-.001}
let zoomQueue=Promise.resolve();
function changeTabZoom(direction){const tab=activeTab();if(!tab?.created||state.page!=='site')return;zoomQueue=zoomQueue.catch(()=>{}).then(async()=>{if(!state.tabs.includes(tab)||!tab.created)return;const current=tabZoom(tab);const factor=direction===0?1:direction>0?(zoomSteps.find(n=>n>current+.001)??zoomSteps.at(-1)):([...zoomSteps].reverse().find(n=>n<current-.001)??zoomSteps[0]);await invoke('set_tab_zoom',{id:tab.id,factor});tab.zoom=factor;renderZoom()}).catch(showError);return zoomQueue}

function el(tag, options={}){const node=document.createElement(tag);if(options.className)node.className=options.className;if(options.text!==undefined)node.textContent=options.text;return node}
function button(text,action,klass='secondary',passEvent=false){const node=el('button',{className:klass,text});node.type='button';node.addEventListener('click',event=>Promise.resolve(passEvent?action(event):action()).catch(showError));return node}
function showError(error){toast(typeof error==='string'?error:(error?.message||t("Произошла ошибка")))}
let toastTimer;
function toast(text){const node=$('#toast');node.textContent=String(text);node.classList.add('visible');clearTimeout(toastTimer);toastTimer=setTimeout(()=>node.classList.remove('visible'),4500)}
async function save(key,value){await invoke('set_setting',{key,value})}
async function load(key,fallback){const value=await invoke('get_setting',{key});return value??fallback}
function bounds(){const r=elements.viewport.getBoundingClientRect();return {x:r.left,y:r.top,width:r.width,height:r.height}}
async function applyBounds(){const tab=activeTab();if(!tab?.created)return;const area=bounds();if(state.page==='site')await invoke('set_tab_bounds',{id:tab.id,bounds:area});else if(state.panelReturnPage==='site'&&['history','bookmarks','downloads','extensions','ai'].includes(state.page)&&!state.snapshot&&!$('#panel-host').hidden){const left=$('#panel-surface').getBoundingClientRect().left;area.width=Math.max(1,Math.min(area.width,left-area.x-8));await invoke('set_tab_bounds',{id:tab.id,bounds:area})}}
let sessionWrites=Promise.resolve();
let sessionTimer=null;
function saveSession(){sessionWrites=sessionWrites.catch(()=>{}).then(()=>save('session',{active:state.active,tabs:state.tabs.map(({id,url,title})=>({id,url,title}))}));return sessionWrites}
function updateStatus(){const active=activeTab();$('#status-page').textContent=active?.url||'QuestNet · '+t('Домой');$('#status-bookmarks').textContent='☆ '+state.bookmarks.length;$('#status-tabs').textContent='◎ '+state.tabs.length;}
function renderTabs(){renderZoom();updateStatus();elements.tabs.replaceChildren();for(const tab of previewTabs()){const item=el('div',{className:`tab${tab.id===state.active?' active':''}`});item.setAttribute('role','tab');item.setAttribute('data-tauri-drag-region','false');item.dataset.tabId=String(tab.id);item.setAttribute('aria-selected',tab.id===state.active?'true':'false');const title=button(tab.url||tab.local?tab.title:t('Новая вкладка'),()=>activate(tab.id),'tab-name');title.title=tab.url||tab.title;const close=button('×',()=>closeTab(tab.id),'tab-close');close.title=t("Закрыть вкладку");item.append(title,close);elements.tabs.append(item)}paintTabDrag()}
// Tabs keep their WebViews: only a temporary DOM preview moves until drop.
// The strip owns capture, so title updates can replace tab nodes mid-drag.
let tabDrag=null,suppressTabClick=false;
function previewTabs(){
 const tabs=[...state.tabs],d=tabDrag;
 if(d?.dragging&&Number.isInteger(d.previewIndex)){
  const from=tabs.findIndex(t=>t.id===d.id);
  if(from>=0){const [source]=tabs.splice(from,1);tabs.splice(Math.min(d.previewIndex,tabs.length),0,source)}
 }
 return tabs;
}
function pointInTabTrack(d,area){return d.x>=area.left&&d.x<=area.right&&d.y>=area.top&&d.y<=area.bottom}
function placeTabGhost(d,area){
 if(!d.ghost)return;
 const width=Math.min(d.width,Math.max(0,area.width)),height=Math.min(d.height,Math.max(0,area.height));
 const left=Math.max(area.left,Math.min(d.x-d.offsetX,area.right-width));
 const top=Math.max(area.top,Math.min(area.top+d.topOffset,area.bottom-height));
 Object.assign(d.ghost.style,{left:`${left}px`,top:`${top}px`,width:`${width}px`,height:`${height}px`});
}
function paintTabDrag(){
 const nodes=[...elements.tabs.querySelectorAll('.tab')],d=tabDrag;
 for(const node of nodes)node.classList.toggle('tab-drag-source',!!d?.dragging&&Number(node.dataset.tabId)===d.id);
 if(!d?.dragging)return;
 const source=nodes.find(n=>Number(n.dataset.tabId)===d.id);if(!source){d.index=null;return}
 const others=nodes.filter(n=>n!==source),area=$('#tabs-track').getBoundingClientRect();
 placeTabGhost(d,area);
 if(!pointInTabTrack(d,area)){d.index=null;d.ghost?.classList.add('invalid');return}
 d.ghost?.classList.remove('invalid');
 // Layout offsets ignore the in-progress animation transform, preventing
 // threshold jitter while neighbouring tabs are sliding out of the way.
 const listLeft=elements.tabs.getBoundingClientRect().left;
 let index=others.findIndex(node=>d.x<listLeft+node.offsetLeft+node.offsetWidth/2);
 if(index<0)index=others.length;d.index=index;d.previewIndex=index;
 if(nodes.indexOf(source)===index)return;
 // FLIP animation: capture current painted positions, move the placeholder,
 // then animate each other tab from its old visual position to the new slot.
 const old=new Map(others.map(node=>[node,node.getBoundingClientRect().left]));
 for(const node of others){node._tabReorderAnimation?.cancel();node._tabReorderAnimation=null}
 elements.tabs.insertBefore(source,others[index]||null);
 for(const node of others){const delta=old.get(node)-node.getBoundingClientRect().left;if(Math.abs(delta)>.5&&node.animate&&!matchMedia('(prefers-reduced-motion: reduce)').matches){node._tabReorderAnimation=node.animate([{transform:`translateX(${delta}px)`},{transform:'translateX(0)'}],{duration:160,easing:'cubic-bezier(.2,.7,.2,1)'})}}
}
function tabDragFrame(){const d=tabDrag;if(!d?.dragging)return;const track=$('#tabs-track'),r=track.getBoundingClientRect();
 if(pointInTabTrack(d,r)){let v=0;if(d.x<r.left+36)v=-Math.min(18,Math.max(0,(r.left+36-d.x)*.6));else if(d.x>r.right-36)v=Math.min(18,Math.max(0,(d.x-r.right+36)*.6));if(v)track.scrollLeft+=v;}
 paintTabDrag();d.frame=window.requestAnimationFrame(tabDragFrame);
}
function endTabDrag(commit){const d=tabDrag;if(!d)return;tabDrag=null;if(d.frame)window.cancelAnimationFrame(d.frame);d.ghost?.remove();document.body.classList.remove('tabs-dragging');
 if(d.dragging){suppressTabClick=true;setTimeout(()=>{suppressTabClick=false},0);try{$('#tabs-track').releasePointerCapture(d.pointerId)}catch(_){};
  if(commit&&d.index!==null){const from=state.tabs.findIndex(tab=>tab.id===d.id);if(from>=0){const others=state.tabs.filter(tab=>tab.id!==d.id);const target=Math.min(d.index,others.length);others.splice(target,0,state.tabs[from]);if(others.some((tab,i)=>tab!==state.tabs[i])){state.tabs=others;saveSession().catch(showError)}}}
  renderTabs();
 }
}
function setupTabReordering(){const track=$('#tabs-track');
 track.addEventListener('pointerdown',event=>{if(event.button!==0||!event.isPrimary&&event.pointerType!=='mouse'||tabDrag)return;const node=event.target.closest?.('.tab');if(!node||!track.contains(node)||event.target.closest('.tab-close')||state.tabs.length<2)return;const id=Number(node.dataset.tabId);if(!state.tabs.some(tab=>tab.id===id))return;tabDrag={id,pointerId:event.pointerId,startX:event.clientX,startY:event.clientY,x:event.clientX,y:event.clientY,dragging:false,index:null,previewIndex:null,ghost:null,frame:0}});
 window.addEventListener('pointermove',event=>{const d=tabDrag;if(!d||event.pointerId!==d.pointerId)return;d.x=event.clientX;d.y=event.clientY;if(!d.dragging&&Math.hypot(d.x-d.startX,d.y-d.startY)>=6){
  d.dragging=true;try{track.setPointerCapture(d.pointerId)}catch(_){};
  const node=[...elements.tabs.children].find(n=>Number(n.dataset.tabId)===d.id);if(!node){endTabDrag(false);return}
  const rect=node.getBoundingClientRect(),area=track.getBoundingClientRect();d.offsetX=d.startX-rect.left;d.width=rect.width;d.height=rect.height;d.topOffset=rect.top-area.top;d.previewIndex=[...elements.tabs.children].indexOf(node);
  d.ghost=node.cloneNode(true);d.ghost.classList.add('tab-drag-ghost');d.ghost.setAttribute('aria-hidden','true');d.ghost.inert=true;
  d.ghost.style.minWidth='0';d.ghost.style.maxWidth='none';document.body.append(d.ghost);document.body.classList.add('tabs-dragging');d.frame=window.requestAnimationFrame(tabDragFrame)
 }
 if(d.dragging){event.preventDefault();paintTabDrag()}});
 window.addEventListener('pointerup',event=>{if(tabDrag&&event.pointerId===tabDrag.pointerId){if(tabDrag.dragging){tabDrag.x=event.clientX;tabDrag.y=event.clientY;paintTabDrag();event.preventDefault()}endTabDrag(true)}});
 window.addEventListener('pointercancel',event=>{if(tabDrag&&event.pointerId===tabDrag.pointerId)endTabDrag(false)});
 window.addEventListener('blur',()=>endTabDrag(false));
 document.addEventListener('keydown',event=>{if(event.key==='Escape'&&tabDrag?.dragging){event.preventDefault();event.stopImmediatePropagation();endTabDrag(false)}},true);
 document.addEventListener('click',event=>{if(suppressTabClick&&track.contains(event.target)){event.preventDefault();event.stopImmediatePropagation();suppressTabClick=false}},true);
}
// Lite mode for weak PCs: no blur, shadows or animations in the browser shell (the websites themselves are unaffected).
function applyLiteMode(){let weak=false;try{weak=(navigator.hardwareConcurrency||8)<=4||(navigator.deviceMemory||8)<=4}catch{}const on=state.settings?.liteMode==='on'||(state.settings?.liteMode!=='off'&&weak);document.documentElement.classList.toggle('lite',on)}
function applyTheme(){applyLiteMode();const light=state.settings.theme==='light'||(state.settings.theme==='system'&&matchMedia('(prefers-color-scheme: light)').matches);document.body.classList.toggle('light',light);document.documentElement.style.setProperty('--accent',state.settings.accent);document.documentElement.style.fontSize=`${state.settings.fontSize||14}px`;$('#sidebar').hidden=!state.settings.sidebar;}
function safeWallpaper(value){return typeof value==='string'&&/^data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(value)&&value.length<2800000?value:null}
function safeIcon(value){return typeof value==='string'&&/^data:image\/(?:png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(value)&&value.length<180000?value:null}
function siteIcon(url){try{const u=new URL(url),host=u.hostname.toLowerCase();const names={'youtube.com':'youtube','www.youtube.com':'youtube','google.com':'google','www.google.com':'google','mail.google.com':'gmail','github.com':'github','www.github.com':'github','vk.com':'vk','www.vk.com':'vk','yandex.ru':'yandex','www.yandex.ru':'yandex'};if(names[host])return `./assets/icons/${names[host]}.png`;if(u.protocol!=='https:'||u.username||u.password)return null;return new URL('/favicon.ico',u.origin).href}catch{return null}}
function quickLinkIcon(item){const source=safeIcon(item.icon)||siteIcon(item.url);const fallback=()=>el('b',{className:'site-icon-fallback',text:(item.name||'?').trim().charAt(0).toUpperCase()||'?'});if(!source)return fallback();const image=document.createElement('img');image.className='site-icon';image.alt='';image.referrerPolicy='no-referrer';image.loading='lazy';image.addEventListener('error',()=>image.replaceWith(fallback()),{once:true});image.src=source;return image}
function renderQuickSidebar(){const container=$('#quick-sidebar');container.replaceChildren();for(const item of state.quickLinks){const node=button('',()=>navigate(item.url),'sidebar-btn');node.title=item.name||item.url;node.setAttribute('aria-label',item.name||item.url);node.append(quickLinkIcon(item));container.append(node)}}
function renderBookmarkViews(){updateStatus();renderQuickSidebar();updateStar()}
function updateTranslate(){const tab=activeTab();const own=(state.settings.translationTarget||'ru').split('-')[0];$('#translate').hidden=!(tab?.url&&tab.language&&tab.language!==own)}
function updateStar(){updateTranslate();const t=activeTab();$('#bookmark').textContent=t?.url&&state.bookmarks.some(x=>x.url===t.url)?'★':'☆'}
// The existing site WebView is temporarily moved into a second native window.
let pipOwner=null,pipQueue=Promise.resolve(),tabSwitching=0;
function pipAction(id,action,notify=false){const task=pipQueue.then(async()=>{const result=await invoke('video_pip',{id,action});if(action==='enter'||action==='auto'){if(result==='started'||result==='already')pipOwner=id;else if(pipOwner===id)pipOwner=null;if(notify&&result==='none')toast(t('На странице нет воспроизводимого видео'));if(result==='rejected')toast(t('Сайт или WebView2 не разрешил мини-плеер'))}else if(result==='exited'||result==='none'){if(pipOwner===id)pipOwner=null}else if(notify)toast(t('Не удалось закрыть мини-плеер'));return result});pipQueue=task.catch(e=>{if(notify)showError(e)});return task}
async function autoPipFor(tab){if(!state.settings.autoPip||!tab?.created||!tab.url)return;try{if(fullscreenId===tab.id)await exitFullscreenBeforeUi();await pipAction(tab.id,'auto')}catch(e){console.warn('PiP unavailable',e)}}
async function restorePipFor(id){await pipQueue;if(pipOwner===id){try{await pipAction(id,'exit')}catch(e){console.warn('PiP exit unavailable',e)}}}
// The site's WebView2 fullscreen event drives the native window and the child bounds.
let fullscreenId=null, fullscreenQueue=Promise.resolve();
async function leaveSiteFullscreen(cancelPage){const id=fullscreenId;if(id===null)return;if(cancelPage)await invoke('cancel_site_fullscreen',{id}).catch(()=>{});await invoke('set_site_fullscreen',{id,enabled:false});fullscreenId=null;document.body.classList.remove('site-fullscreen');await applyBounds()}
async function processSiteFullscreen({id,enabled}){if(enabled&&pipOwner===id)return;if(enabled){if(state.page!=='site'||id!==state.active||!activeTab()?.created)return;if(fullscreenId!==null&&fullscreenId!==id)await leaveSiteFullscreen(true);if(fullscreenId===id)return;await invoke('set_site_fullscreen',{id,enabled:true});fullscreenId=id;if(state.page!=='site'||state.active!==id){await leaveSiteFullscreen(true);return}document.body.classList.add('site-fullscreen');try{await applyBounds()}catch(e){await leaveSiteFullscreen(true).catch(()=>{});throw e}}else if(fullscreenId===id)await leaveSiteFullscreen(false)}
async function exitFullscreenBeforeUi(){await fullscreenQueue;await leaveSiteFullscreen(true)}
async function activate(id,{skipAutoPip=false}={}){tabSwitching++;try{await exitFullscreenBeforeUi();const tab=state.tabs.find(t=>t.id===id);if(!tab)return;const previous=activeTab();if(!skipAutoPip&&previous&&previous.id!==id&&state.page==='site')await autoPipFor(previous);await restorePipFor(id);state.active=id;state.page=localPages.includes(tab.local)?tab.local:tab.url?'site':'home';elements.address.value=tab.local==='settings'?'questnet://settings':tab.url||'';renderTabs();renderBookmarkViews();if(tab.url&&!tab.created){await invoke('show_tab',{id:null});await invoke('new_tab',{id:tab.id,url:tab.url,bounds:bounds()});tab.created=true;invoke('extension_refresh').catch(()=>{})}await updatePage();await saveSession()}finally{tabSwitching--}}
// A link from outside (default browser, second launch): reuse an empty start tab, otherwise open a new tab.
async function openExternal(url){const cur=activeTab();if(!(cur&&!cur.url&&!cur.created))await addTab();await navigate(url)}
async function addTab(){const id=state.nextId++;state.tabs.push({id,url:null,title:t("Новая вкладка"),created:false});await activate(id);const track=$('#tabs-track');track.scrollLeft=track.scrollWidth}
async function closeTab(id){if(fullscreenId===id)await exitFullscreenBeforeUi();await pipQueue;if(pipOwner===id)await restorePipFor(id);const index=state.tabs.findIndex(t=>t.id===id);if(index<0)return;const tab=state.tabs[index];if(tab.created)await invoke('close_tab',{id});state.tabs.splice(index,1);if(!state.tabs.length){const fresh=state.nextId++;state.tabs.push({id:fresh,url:null,title:t("Новая вкладка"),created:false})}if(state.active===id)await activate(state.tabs[Math.min(index,state.tabs.length-1)].id);else {renderTabs();await saveSession()}}
async function navigate(value){await exitFullscreenBeforeUi();hideSuggestions(false);const tab=activeTab();if(!tab)return;await restorePipFor(tab.id);const id=tab.id;const url=await invoke('resolve_address',{input:value,search:state.settings.search});if(!state.tabs.includes(tab))return;
  if(tab.created)await invoke('navigate',{id,url});else if(state.active===id){await invoke('show_tab',{id:null});await invoke('new_tab',{id,url,bounds:bounds()});tab.created=true;invoke('extension_refresh').catch(()=>{})}
  tab.local=null;tab.draft='';tab.url=url;try{tab.title=new URL(url).hostname}catch{tab.title=url}if(state.active===id){hidePanel();state.page='site';elements.page.hidden=true;elements.address.value=url;await invoke('show_tab',{id})}renderTabs();renderBookmarkViews();await saveSession();
}
const panelPages=new Set(['bookmarks','history','downloads','extensions','vault','hot','ai']);
// Pages that live in their own browser tab (like chrome://settings).
const localPages=['feedback','settings'];
const overlayPages=['history','bookmarks','downloads','extensions','ai'];
// A native site view always paints above the HTML shell. Before a popover panel opens over a site,
// take a still image of the site, show it as the backdrop and hide the native view, so the panel
// looks exactly like it does on the home page (no shrunken site, no black strip).
async function snapshotSite(tab){
 try{const data=await invoke('tab_snapshot',{id:tab.id});
  if(typeof data==='string'&&data.length>100&&data.length<24000000){const url='data:image/jpeg;base64,'+data;try{const img=new Image();img.src=url;await img.decode()}catch{}state.snapshot=true;elements.viewport.style.backgroundImage='url('+url+')';elements.viewport.style.backgroundSize='100% 100%';elements.viewport.style.backgroundRepeat='no-repeat';return true}
 }catch(e){console.info('site snapshot unavailable, using side layout',e)}
 clearSnapshot();return false;
}
function clearSnapshot(){state.snapshot=false;elements.viewport.style.backgroundImage=''}
function hidePanel(){const host=$('#panel-host');host.hidden=true;$('#panel-body').replaceChildren();clearSnapshot()}
function panelTitle(page){return {bookmarks:t('Закладки'),history:t('История'),downloads:t('Загрузки'),extensions:t('Расширения'),vault:t('Пароли'),settings:t('Настройки'),hot:'Hot Tabs Killer',ai:'QuestAI'}[page]||''}
function renderPanelHeader(){const host=$('#panel-host'),page=state.page;host.className='panel-host '+(['settings','vault','hot'].includes(page)?'modal-panel':page==='ai'?'assistant-panel':'popover-panel');$('#panel-surface').setAttribute('aria-modal',String(['settings','vault','hot'].includes(page)));const head=$('#panel-head-content');head.replaceChildren();if(page==='history'||page==='bookmarks'){for(const [key,label] of [['history','История'],['bookmarks','Закладки']]){const tab=button(t(label),()=>goPage(key),'panel-tab');tab.classList.toggle('active',page===key);head.append(tab)}const title=el('span',{className:'sr-only',text:panelTitle(page)});title.id='panel-title';head.append(title)}else{head.append(el('span',{className:'panel-symbol',text:({settings:'⚙',vault:'⚿',downloads:'⇩',extensions:'♧',ai:'✦',hot:'◈'})[page]||'✦'}));const title=el('strong',{text:panelTitle(page)});title.id='panel-title';head.append(title)}}
async function closePanel(){if(!panelPages.has(state.page))return;state.page=state.panelReturnPage==='site'&&activeTab()?.created?'site':localPages.includes(state.panelReturnPage)&&activeTab()?.local===state.panelReturnPage?state.panelReturnPage:'home';await updatePage()}
async function goPage(page){await exitFullscreenBeforeUi();if(page==='settings'){await openSettingsTab();return}if(panelPages.has(page)){if(state.page===page){await closePanel();return}if(!panelPages.has(state.page))state.panelReturnPage=state.page==='site'?'site':localPages.includes(state.page)?state.page:'home';if(state.page==='site'&&overlayPages.includes(page)){const siteTab=activeTab();if(siteTab?.created)await snapshotSite(siteTab)}state.page=page;await updatePage();if(page==='hot')sampleResources();if(page==='downloads')pruneMissingDownloads();if(page==='vault'){try{state.vault=await invoke('vault_list');state.vaultError=''}catch(e){state.vaultError=String(e)}if(state.page==='vault')renderVault()}if(page==='extensions'){try{state.extensionError='';await invoke('extension_refresh')}catch(e){state.extensionError=String(e);if(state.page==='extensions')renderExtensions()}}}else{state.page=page;await updatePage()}}
async function updatePage(){renderZoom();const tab=activeTab();const site=state.page==='site'&&tab?.created;await invoke('show_tab',{id:site?tab.id:null});for(const b of document.querySelectorAll('[data-page]'))b.classList.toggle('selected',b.dataset.page===state.page);if(site){hidePanel();elements.page.hidden=true;await applyBounds();return}elements.page.hidden=!!state.snapshot;if(panelPages.has(state.page)){if(!state.snapshot&&!elements.page.querySelector('.home'))renderHome();renderPanelHeader();$('#panel-host').hidden=false;$('#panel-host').style.setProperty('--panel-top',Math.round(elements.viewport.getBoundingClientRect().top+8)+'px');renderPage();if(state.panelReturnPage==='site'&&tab?.created&&['history','bookmarks','downloads','extensions','ai'].includes(state.page)){elements.page.hidden=true;if(state.snapshot)return;await applyBounds();await invoke('show_tab',{id:tab.id})}}else{hidePanel();renderPage()}}
function section(title,subtitle){const target=panelPages.has(state.page)?$('#panel-body'):elements.page;target.replaceChildren();const wrap=el('section',{className:'section'}),h=el('h2',{text:title}),p=el('p',{className:'muted',text:subtitle});wrap.append(h,p);target.append(wrap);return wrap}
function card(title){const c=el('div',{className:'card'});c.append(el('h3',{text:title}));return c}
function appendRow(container,title,subtitle,actions){const row=el('div',{className:'row'}),info=el('div',{className:'row-info'});info.append(el('strong',{text:title}),el('small',{text:subtitle}));row.append(info);const group=el('div');for(const a of actions)group.append(a);row.append(group);container.append(row)}
function renderPage(){if(state.page==='home')return renderHome();if(state.page==='feedback')return renderFeedback();if(state.page==='settings')return renderSettings();if(state.page==='bookmarks')return renderList('bookmarks');if(state.page==='history')return renderList('history');if(state.page==='downloads')return renderDownloads();if(state.page==='vault')return renderVault();if(state.page==='extensions')return renderExtensions();if(state.page==='settings')return renderSettings();if(state.page==='hot')return renderHotTabs();if(state.page==='ai')return renderAI();}
function updateHomeMetrics(){const cpu=$('#home-cpu'),ram=$('#home-ram');if(!cpu||!ram)return;const m=state.tabs.some(tab=>tab.created)?state.metrics:null;cpu.textContent=m?.cpu==null?'—':m.cpu.toFixed(1)+'%';ram.textContent=m?.bytes==null?'—':formatBytes(m.bytes);$('#home-cpu-bar').style.width=m?.cpu==null?'0%':Math.min(100,m.cpu)+'%';$('#home-ram-bar').style.width=m?.bytes==null?'0%':Math.min(100,m.bytes/(state.settings.ramLimit*1024*1024)*100)+'%'}
function renderHome(){
 elements.page.replaceChildren($('#home-template').content.cloneNode(true));applyStaticLanguage();updateClock();updateHomeMetrics();const wallpaper=safeWallpaper(state.settings.wallpaper);if(state.settings.wallpaper==='none')elements.page.querySelector('.home').classList.add('no-wallpaper');if(wallpaper)elements.page.querySelector('.home').style.backgroundImage=`linear-gradient(${document.body.classList.contains('light')?'#fffffff0, #ffffffb8':'#0009, #09090be8'}), url("${wallpaper}")`;
 $('#home-search').addEventListener('submit',e=>{e.preventDefault();navigate(e.currentTarget.elements.q.value).catch(showError)});
 for(const item of state.quickLinks){const wrap=el('div',{className:'tile-wrap'}),tile=button('',()=>navigate(item.url),'tile');tile.append(quickLinkIcon(item));tile.append(el('small',{text:item.name||item.url}));wrap.append(tile);const remove=button('×',async()=>{state.quickLinks=state.quickLinks.filter(x=>x.url!==item.url);await save('quickLinks',state.quickLinks);renderQuickSidebar();renderHome()},'tile-remove');remove.title=t('Удалить');remove.setAttribute('aria-label',t('Удалить')+' '+item.name);wrap.append(remove);$('#tiles').append(wrap)}
 const add=button('',()=>{$('#quick-overlay').hidden=false;$('#quick-form input[name=name]').focus()},'tile tile-add');add.append(el('b',{text:'+'}),el('small',{text:t('Добавить сайт')}));$('#tiles').append(add);
 if(state.bookmarks.length){const area=$('#home-bookmarks');area.append(el('h3',{className:'home-caption home-bookmark-heading',text:'☆  '+t('Закладки')}));const list=el('div',{className:'home-bookmark-list'});for(const item of state.bookmarks.slice(0,12))list.append(button('☆  '+(item.title||item.url),()=>navigate(item.url)));area.append(list)}
 $('#home-gx-open').addEventListener('click',()=>goPage('hot').catch(showError));$('#quick-cancel').addEventListener('click',()=>{$('#quick-overlay').hidden=true});$('#quick-overlay').addEventListener('click',e=>{if(e.target===e.currentTarget)e.currentTarget.hidden=true});
 const form=$('#quick-form');form.addEventListener('submit',async e=>{e.preventDefault();try{const name=form.elements.name,url=form.elements.url,icon=form.elements.icon;const address=await invoke('resolve_address',{input:url.value,search:state.settings.search});if(!/^https?:\/\//i.test(address))throw Error(t('Некорректный адрес сайта'));if(state.quickLinks.some(x=>x.url===address))throw Error(t('Этот сайт уже добавлен'));if(!name.value.trim())throw Error(t('Название сайта'));if(state.quickLinks.length>=64)throw Error(t('Достигнут предел плиток'));let image=null;const file=icon.files?.[0];if(file){if(!['image/png','image/jpeg','image/webp','image/gif'].includes(file.type)||file.size>128*1024)throw Error(t('Иконка должна быть PNG, JPEG, GIF или WebP не больше 128 КБ'));image=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=()=>reject(Error(t('Не удалось прочитать иконку')));reader.readAsDataURL(file)});if(!safeIcon(image))throw Error(t('Не удалось прочитать иконку'))}state.quickLinks.push({name:name.value.trim(),url:address,icon:image});await save('quickLinks',state.quickLinks);renderQuickSidebar();renderHome()}catch(error){showError(error)}});
 if(state.tabs.some(tab=>tab.created))sampleResources();
}
function renderList(which){const bookmarks=which==='bookmarks';const wrap=section(bookmarks?t('Закладки'):t('История'),bookmarks?t('Сохранённые сайты'):t('Последние посещённые страницы'));const filter=document.createElement('input');filter.className='panel-filter';filter.placeholder=t('Фильтр…');filter.setAttribute('aria-label',t('Фильтр…'));wrap.append(filter);const items=bookmarks?state.bookmarks:state.history;const box=card(bookmarks?t('Ваши закладки'):t('Недавние страницы'));box.classList.add('history-list');if(!items.length)box.append(el('p',{className:'muted empty-panel',text:t('Пока пусто')}));for(const item of items){appendRow(box,item.title||item.url,item.url,[button(t('Открыть'),()=>navigate(item.url)),button(t('Удалить'),async()=>{state[which]=state[which].filter(x=>x.url!==item.url);await save(which,state[which]);renderBookmarkViews();renderList(which)})])}filter.addEventListener('input',()=>{const q=filter.value.trim().toLocaleLowerCase();for(const row of box.querySelectorAll('.row'))row.hidden=!row.textContent.toLocaleLowerCase().includes(q)});wrap.append(box)}
function syncGX(){const r=$('#gx-ram'),c=$('#gx-cpu');r.value=state.settings.ramLimit;c.value=state.settings.cpuLimit;$('#gx-ram-value').textContent=`${state.settings.ramLimit} MB`;$('#gx-cpu-value').textContent=`${state.settings.cpuLimit}%`;$('#gx-enabled').checked=!!state.settings.gxEnabled}
async function sampleResources(){if(document.hidden||state.metricsBusy||(!state.settings.gxEnabled&&state.page!=='hot'&&!(state.page==='home'&&state.tabs.some(tab=>tab.created))))return;state.metricsBusy=true;try{const data=await invoke('get_tab_usage');state.metrics=data;state.metricsError='';if(state.settings.gxEnabled&&(data.bytes>state.settings.ramLimit*1024*1024||(data.cpu!=null&&data.cpu>state.settings.cpuLimit)))await invoke('suspend_background',{active:state.active});if(state.page==='hot')renderHotTabs();if(state.page==='home')updateHomeMetrics()}catch(err){state.metricsError=String(err);if(state.page==='hot')renderHotTabs()}finally{state.metricsBusy=false}}
function renderHotTabs(){const wrap=section('Hot Tabs Killer',t('Оценка ресурсов открытых вкладок'));const box=card(t('Открытые вкладки'));box.append(el('p',{className:'muted',text:t('Показатели приблизительные: процессы могут быть общими для нескольких вкладок. Память общей оболочки может учитываться не полностью.')}));if(state.metricsError)box.append(el('p',{className:'muted',text:state.metricsError}));const metrics=state.metrics;if(metrics){box.append(el('p',{text:`${t('Память')}: ${formatBytes(metrics.bytes)} · CPU: ${metrics.cpu==null?'—':metrics.cpu.toFixed(1)+'%'}`}));const usage=new Map(metrics.tabs.map(x=>[x.id,x]));const tabs=[...state.tabs].sort((a,b)=>(usage.get(b.id)?.bytes??-1)-(usage.get(a.id)?.bytes??-1));for(const tab of tabs){const m=usage.get(tab.id);const detail=m?.bytes!=null?`${formatBytes(m.bytes)} · CPU ${m.cpu==null?'—':m.cpu.toFixed(1)+'%'}`:t('Нет данных');appendRow(box,tab.url?tab.title:t('Новая вкладка'),detail,[button(t('Закрыть вкладку'),()=>closeTab(tab.id))])}}else if(!state.metricsError)box.append(el('p',{className:'muted',text:t('Измерение ресурсов…')}));box.append(button(t('Обновить'),sampleResources));wrap.append(box)}
function renderVault(){
 const wrap=section(t('Пароли'),t('Пароли хранятся в диспетчере учётных данных Windows. Логин и адрес хранятся отдельно в настройках QuestNet.'));const form=document.createElement('form');form.className='vault-form';const box=card(t('Добавить пароль'));const url=document.createElement('input'),username=document.createElement('input'),password=document.createElement('input');url.type='url';url.placeholder=t('Адрес сайта');url.required=true;username.placeholder=t('Логин');username.required=true;username.autocomplete='off';password.type='password';password.placeholder=t('Пароль');password.required=true;password.autocomplete='new-password';const submit=el('button',{className:'primary',text:t('Сохранить')});submit.type='submit';form.append(url,username,password,submit);box.append(form);wrap.append(box);form.addEventListener('submit',async e=>{e.preventDefault();submit.disabled=true;try{state.vault=await invoke('vault_add',{url:url.value,username:username.value,password:password.value});password.value='';state.vaultError='';if(state.page==='vault')renderVault()}catch(err){showError(err);submit.disabled=false}});
 const list=card(t('Сохранённые пароли'));if(state.vaultError)list.append(el('p',{className:'muted',text:state.vaultError}));else if(!state.vault.length)list.append(el('p',{className:'muted',text:t('Сохранённых паролей пока нет')}));for(const entry of state.vault){let field=null;const reveal=button(t('Показать пароль'),async()=>{if(field){field.remove();field=null;reveal.textContent=t('Показать пароль');return}reveal.disabled=true;try{const secret=await invoke('vault_reveal',{id:entry.id});if(state.page!=='vault'||!reveal.isConnected)return;field=document.createElement('input');field.className='vault-secret';field.type='text';field.readOnly=true;field.value=secret;field.setAttribute('aria-label',t('Пароль'));reveal.parentElement.append(field);reveal.textContent=t('Скрыть пароль')}catch(error){showError(error)}finally{reveal.disabled=false}});const remove=button(t('Удалить'),async()=>{if(!window.confirm(t('Удалить сохранённый пароль?')))return;state.vault=await invoke('vault_delete',{id:entry.id});if(state.page==='vault')renderVault()});appendRow(list,entry.username,entry.url,[reveal,remove])}wrap.append(list)
}
// Describe the most important permissions without hiding unknown permissions or site patterns.
function summarizeStorePermissions(permissions){
 const known={proxy:'Настройка прокси-соединения',storage:'Хранение данных расширения',webRequest:'Доступ к сетевым запросам',webRequestBlocking:'Изменение сетевых запросов',declarativeNetRequest:'Фильтрация сетевых запросов',webRequestAuthProvider:'Обработка сетевой авторизации',scripting:'Выполнение скриптов на разрешённых сайтах',tabs:'Доступ к вкладкам',management:'Управление расширениями',privacy:'Изменение настроек конфиденциальности',cookies:'Доступ к файлам cookie',history:'Доступ к истории',bookmarks:'Доступ к закладкам',downloads:'Управление загрузками',notifications:'Показ уведомлений',browsingData:'Удаление данных браузера',clipboardRead:'Чтение буфера обмена',clipboardWrite:'Изменение буфера обмена',nativeMessaging:'Обмен данными с приложениями на компьютере',geolocation:'Запрос местоположения',alarms:'Планирование задач',background:'Работа в фоне'};
 const result=[],seen=new Set();for(const line of permissions){const i=line.indexOf(': ');if(i<0){if(!seen.has(line)){seen.add(line);result.push(line)}continue}const group=line.slice(0,i),value=line.slice(i+2);let label;
  if(group==='Доступ к сайтам'||group==='Скрипты на сайтах'||group==='Необязательный доступ к сайтам')label=(value==='<all_urls>'||value==='*://*/*'?'Доступ к данным на всех сайтах':(group==='Скрипты на сайтах'?'Скрипты на сайтах':'Доступ к сайтам'))+' ('+value+')';
  else label=known[value]||('Другое разрешение: '+value);
  if(group.startsWith('Необязатель'))label='Может запрашиваться позже: '+label;
  if(!seen.has(label)){seen.add(label);result.push(label)}
 }
 return result.length?result:['В манифесте нет заявленных разрешений.'];
}
// Site WebViews sit above the HTML shell, so a bottom toast can be invisible.
function reportExtensionPopupError(error){const message=typeof error==='string'?error:(error?.message||'Неизвестная ошибка');window.alert('Не удалось открыть меню расширения.\n\n'+message)}
let extensionOpenPending=false;
function renderExtensionShortcuts(){
 const bar=$('#extension-shortcuts');bar.replaceChildren();
 for(const ext of state.extensions.filter(x=>x.enabled&&x.popup).slice(0,10)){
  const b=document.createElement('button');b.type='button';b.className='extension-shortcut';b.title='Открыть '+ext.name;b.setAttribute('aria-label',b.title);
  const img=document.createElement('img');img.alt='';const icon=typeof ext.iconData==='string'&&ext.iconData.length<180000&&/^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(ext.iconData)?ext.iconData:null;
  const fallback=el('span',{text:'♧'});if(icon){img.src=icon;fallback.hidden=true;img.addEventListener('error',()=>{img.hidden=true;fallback.hidden=false})}else img.hidden=true;
  b.append(img,fallback);b.addEventListener('click',event=>openExtensionPopup(ext,b,event));bar.append(b);
 }
}
async function openExtensionPopup(ext,control,event){
 if(extensionOpenPending||!ext?.enabled||!ext?.popup)return;
 const r=control.getBoundingClientRect(),pointer=event?.detail>0,anchor={x:r.left,y:r.bottom,viewportWidth:window.innerWidth,viewportHeight:window.innerHeight};extensionOpenPending=true;
 console.info('[QuestNet popup] click received', {id:ext.id, pointer, x:anchor.x, y:anchor.y, page:state.page});
 let phase='закрытие панели расширений';
 const watchdog=window.setTimeout(()=>reportExtensionPopupError('Меню не открылось за 15 секунд. Этап: '+phase+'. Перезапустите QuestNet и сообщите этот этап.'),15000);
 try{if(state.page==='extensions'){await closePanel();console.info('[QuestNet popup] panel closed')}phase='создание окна и запуск WebView2';console.info('[QuestNet popup] invoking native command', {id:ext.id});await invoke('extension_open_popup',{id:ext.id,anchor});console.info('[QuestNet popup] native command returned', {id:ext.id})}catch(error){reportExtensionPopupError('Этап: '+phase+'. '+String(error))}finally{window.clearTimeout(watchdog);extensionOpenPending=false}
}
let storeInstallBusy=false;
function showStoreConsent(preview){
 return new Promise(resolve=>{
  const overlay=$('#store-consent'),title=$('#store-consent-name'),id=$('#store-consent-id'),list=$('#store-consent-permissions');
  title.textContent='«'+String(preview.name||preview.id)+'»';id.textContent='ID: '+preview.id;list.replaceChildren();
  $('#store-consent-version').textContent='Chrome Web Store · проверенная подпись'+(preview.version?' · версия '+String(preview.version):'');
  const image=$('#store-consent-icon'),fallback=$('#store-consent-fallback'),icon=typeof preview.iconData==='string'&&preview.iconData.length<180000&&/^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(preview.iconData)?preview.iconData:null;
  image.hidden=!icon;fallback.hidden=!!icon;if(icon)image.src=icon;else image.removeAttribute('src');image.onerror=()=>{image.hidden=true;fallback.hidden=false};
  const permissions=Array.isArray(preview.permissions)?preview.permissions.map(String):[];
  if(!permissions.length)list.append(el('li',{text:'В манифесте нет заявленных прав.'}));else for(const item of permissions)list.append(el('li',{text:item}));
  const summary=$('#store-consent-summary');summary.replaceChildren();for(const item of summarizeStorePermissions(permissions))summary.append(el('li',{text:item}));
  $('.store-details').open=false;
  const blocks=[document.querySelector('.chrome'),document.querySelector('.body'),document.querySelector('.statusbar'),$('#panel-host')].filter(Boolean);
  const previous=blocks.map(node=>node.inert);blocks.forEach(node=>node.inert=true);
  const accept=$('#store-consent-accept'),cancel=$('#store-consent-cancel');let done=false;
  function finish(value){if(done)return;done=true;overlay.hidden=true;blocks.forEach((node,i)=>node.inert=previous[i]);accept.removeEventListener('click',yes);cancel.removeEventListener('click',no);document.removeEventListener('keydown',keys,true);resolve(value)}
  function yes(){finish(true)}function no(){finish(false)}
  function keys(e){e.stopPropagation();if(e.key==='Escape'){e.preventDefault();no()}else if(e.key==='Tab'){e.preventDefault();const focusables=[$('.store-details summary'),cancel,accept];let i=focusables.indexOf(document.activeElement);i=e.shiftKey?(i<=0?focusables.length-1:i-1):(i+1)%focusables.length;focusables[i].focus()}}
  accept.addEventListener('click',yes);cancel.addEventListener('click',no);document.addEventListener('keydown',keys,true);overlay.hidden=false;cancel.focus();
 });
}
async function installStoreById(id){
 if(storeInstallBusy)return;if(!/^[a-p]{32}$/.test(id))throw Error('ID расширения: 32 буквы от a до p');storeInstallBusy=true;
 let token=null;try{
  toast('Загрузка и проверка CRX…');const preview=await invoke('extension_prepare_store',{id});token=preview.token;
  // Tauri site views are native siblings and would cover HTML; hide before showing the modal.
  await invoke('show_tab',{id:null});let accepted=false;
  try{accepted=await showStoreConsent(preview)}finally{await updatePage()}
  if(!accepted){await invoke('extension_cancel_store',{token});token=null;toast('Установка отменена');return}
  await invoke('extension_install_store',{id,token});token=null;toast('Запрос отправлен WebView2. Дождитесь результата.');
 }finally{if(token)await invoke('extension_cancel_store',{token}).catch(()=>{});storeInstallBusy=false}
}
// Local, in-shell page shown after an extension is removed. Nothing typed here is sent or stored:
// the draft lives only in the tab object in memory and is not part of the saved session.
function renderFeedback(){
 const tab=activeTab();if(!tab||tab.local!=='feedback')return;elements.page.replaceChildren();
 const wrap=el('section',{className:'section feedback-page'});
 wrap.append(el('h2',{text:'Расширение удалено'}),el('p',{className:'muted',text:(tab.extName?'«'+tab.extName+'» удалено из QuestNet. ':'Расширение удалено из QuestNet. ')+'Если хотите, напишите, почему вы его удалили.'}));
 const area=document.createElement('textarea');area.id='feedback-text';area.rows=8;area.maxLength=4000;area.placeholder='Причина удаления (необязательно)';area.value=tab.draft||'';
 area.addEventListener('input',()=>{tab.draft=area.value});
 wrap.append(area,el('p',{className:'muted',text:'Этот текст никуда не отправляется и не сохраняется. Просто закройте вкладку, когда закончите.'}),button('Закрыть вкладку',()=>closeTab(tab.id)));
 elements.page.append(wrap);
}
async function openSettingsTab(){const existing=state.tabs.find(t=>t.local==='settings');if(existing){if(state.active!==existing.id||state.page!=='settings')await activate(existing.id);return}const id=state.nextId++;state.tabs.push({id,url:null,title:t('Настройки'),created:false,local:'settings'});await activate(id)}
async function openFeedbackTab(name){
 const id=state.nextId++;state.tabs.push({id,url:null,title:'Удаление расширения',created:false,local:'feedback',extName:String(name||'').slice(0,200),draft:''});await activate(id);
}
function renderExtensions(){
 const wrap=section(t('Расширения'),t('Управление расширениями WebView2'));const install=card(t('Установка расширений'));
 install.append(el('p',{className:'muted',text:'Chrome Web Store: подпись CRX и ID проверяются до показа прав. Для установки откройте вкладку любого сайта.'}));
 const label=el('label',{text:'ID расширения Chrome Web Store'}), input=document.createElement('input');input.type='text';input.id='store-extension-id';input.placeholder='32 буквы a–p';input.maxLength=32;input.autocomplete='off';label.append(input);
 const storeButton=button('Установить из Chrome Web Store',()=>installStoreById(input.value.trim().toLowerCase()),'primary');storeButton.id='store-install-button';
 install.append(label,storeButton,el('p',{className:'muted',text:'Ручной импорт CRX не проверяет подпись; выбирайте только доверенные файлы.'}),button(t('Установить из папки'),()=>invoke('extension_install',{kind:'folder'})),button(t('Установить из CRX'),async()=>{if(!window.confirm('Подпись локального CRX не проверяется. Установить только если доверяете источнику?'))return;await invoke('extension_install',{kind:'crx'})}));wrap.append(install);
 const list=card(t('Установленные расширения'));if(state.extensionError)list.append(el('p',{className:'muted',text:state.extensionError}));else if(!state.extensionsLoaded)list.append(el('p',{className:'muted',text:t('Загрузка списка…')}));else if(!state.extensions.length)list.append(el('p',{className:'muted',text:t('Расширений пока нет')}));
 for(const ext of state.extensions){const actions=[];if(ext.popup){const open=button('Открыть меню',event=>openExtensionPopup(ext,open,event),'secondary',true);open.disabled=!ext.enabled;actions.push(open)}actions.push(button(ext.enabled?t('Отключить'):t('Включить'),()=>invoke('extension_toggle',{id:ext.id,enabled:!ext.enabled})),button('Удалить',async()=>{if(!window.confirm('Удалить «'+ext.name+'» из профиля WebView2? Папка с файлами останется на диске.'))return;(state.removing||={})[ext.id]=ext.name;try{await invoke('extension_remove',{id:ext.id})}catch(e){delete state.removing[ext.id];throw e}toast('Запрос на удаление отправлен WebView2.')}));appendRow(list,ext.name,ext.id+(ext.popup?'':' · меню недоступно или папка не привязана'),actions)}wrap.append(list)
}
function renderDownloadProgress(){
 const button=$('.toolbar-action[data-page="downloads"]'),ring=button.querySelector('.download-ring'),circle=ring.querySelector('.ring-value');
 const active=state.downloads.filter(item=>item.status==='downloading'||item.status==='paused');ring.hidden=!active.length;
 if(!active.length){ring.classList.remove('indeterminate');button.title=t('Загрузки');button.setAttribute('aria-label',t('Загрузки'));return}
 const unknown=active.some(item=>!Number.isFinite(item.total)||item.total<=0);ring.classList.toggle('indeterminate',unknown&&active.some(item=>item.status==='downloading'));
 let label=t('Загрузка…');if(!unknown){const total=active.reduce((n,item)=>n+item.total,0),received=active.reduce((n,item)=>n+Math.max(0,Math.min(item.total,Number(item.received)||0)),0);const percent=Math.round(100*received/total);circle.style.strokeDashoffset=String(100-percent);label=t('Загрузки')+' · '+percent+'%'}else circle.style.strokeDashoffset='70';
 button.title=label;button.setAttribute('aria-label',label);
}
let noticeTimer=null,noticeDownload=null;
function hideDownloadNotice(){window.clearTimeout(noticeTimer);noticeDownload=null;$('#download-notice').hidden=true;applyBounds().catch(showError)}
function showDownloadNotice(item){
 const notice=$('#download-notice'),name=(item.path||item.url||t('Файл')).split(/[\\/]/).pop()||t('Файл');noticeDownload=item.id;
 const text=item.status==='done'?t('Загрузка завершена'):item.status==='interrupted'?t('Загрузка прервана'):t('Загрузка началась');
 $('#download-notice-text').textContent=text+' · '+name;$('#download-notice-open').hidden=item.status!=='done'||!item.path;
 notice.hidden=false;applyBounds().catch(showError);window.clearTimeout(noticeTimer);noticeTimer=window.setTimeout(hideDownloadNotice,8000);
}
function setupDownloadDrag(){
 let pending=null;
 $('#panel-body').addEventListener('pointerdown',event=>{const handle=event.target.closest?.('.download-drag');if(!handle||event.button!==0||event.pointerType==='touch')return;const id=Number(handle.dataset.downloadId);if(!Number.isSafeInteger(id))return;pending={id,x:event.clientX,y:event.clientY};event.preventDefault()});
 window.addEventListener('pointermove',event=>{if(!pending||(event.buttons&1)===0)return;const p=pending;if(Math.hypot(event.clientX-p.x,event.clientY-p.y)<6)return;pending=null;event.preventDefault();invoke('download_drag',{id:p.id}).catch(showError)});
 window.addEventListener('pointerup',()=>{pending=null});window.addEventListener('pointercancel',()=>{pending=null});window.addEventListener('blur',()=>{pending=null});window.addEventListener('focus',()=>{if(state.page==='downloads')pruneMissingDownloads()});
}
async function pruneMissingDownloads(){
 const finished=state.downloads.filter(d=>d.status==='done'&&d.path&&!deletedDownloads.has(d.id));
 if(!finished.length)return;
 try{const gone=await invoke('downloads_missing',{items:finished.map(d=>({id:d.id,path:d.path}))});
  if(Array.isArray(gone)&&gone.length){const set=new Set(gone);state.downloads=state.downloads.filter(d=>!set.has(d.id));if(state.page==='downloads')renderDownloads()}
 }catch(e){console.info('download check unavailable',e)}
}
const downloadFinished=d=>d.status!=='downloading'&&d.status!=='paused';
function renderDownloads(){
 const wrap=section(t('Загрузки'),t('Файлы, скачанные в текущем запуске')),box=card(t('Загрузки'));
 if(!state.downloads.length){const empty=el('div',{className:'empty-panel'});empty.append(el('div',{className:'empty-icon',text:'⇩'}),el('strong',{text:t('Пока нет загрузок')}),el('p',{className:'muted',text:t('Скачайте файл с сайта')}));box.append(empty)}
 if(state.downloads.some(downloadFinished)){const clear=button(t('Очистить список'),()=>{state.downloads=state.downloads.filter(d=>!downloadFinished(d));renderDownloads()},'download-clear');box.append(clear)}
 for(const item of state.downloads){
  const row=el('div',{className:'row download-row'}),head=el('div',{className:'download-head'}),info=el('div',{className:'row-info'});
  const name=(item.path||item.url||t('Файл')).split(/[\\/]/).pop()||t('Файл'),deleted=deletedDownloads.has(item.id),missing=unavailableDownloads.has(item.id),busy=deletingDownloads.has(item.id),ready=item.status==='done'&&!!item.path&&!deleted&&!missing&&!busy;
  const statuses={downloading:t('Загружается'),paused:t('Приостановлено'),interrupted:t('Прервано'),done:t('Завершено')};
  const filename=el('strong',{text:name});if(ready){filename.classList.add('download-drag');filename.dataset.downloadId=String(item.id);filename.title=t('Удерживайте и перетащите файл в папку');filename.setAttribute('aria-label',name+' · '+filename.title)}
  info.append(filename,el('small',{text:`${deleted?t('Файл удалён'):missing?t('Файл перемещён или недоступен'):(statuses[item.status]||item.status)} · ${formatBytes(item.received)}${item.total>0?t(' из ')+formatBytes(item.total):''}`}));
  if(ready)info.append(el('small',{className:'download-drag-hint',text:t('Удерживайте имя и перетащите в папку')}));
  const trash=button('',async()=>{
   if(!ready||deletingDownloads.has(item.id))return;
   if(!window.confirm(`${t('Удалить файл навсегда?')}\n\n${item.path}\n\n${t('Файл будет удалён без перемещения в корзину. Это действие нельзя отменить через корзину.')}`))return;
   deletingDownloads.add(item.id);if(state.page==='downloads')renderDownloads();
   try{await invoke('download_action',{id:item.id,action:'delete'});deletedDownloads.add(item.id);}
   finally{deletingDownloads.delete(item.id);if(state.page==='downloads')renderDownloads();}
  },'download-delete');
  trash.disabled=!ready;trash.title=t('Удалить файл навсегда');trash.setAttribute('aria-label',trash.title);
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg');for(const [k,v] of Object.entries({viewBox:'0 0 24 24',fill:'none',stroke:'currentColor','stroke-width':'1.8','stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true'}))svg.setAttribute(k,v);
  const path=document.createElementNS(ns,'path');path.setAttribute('d','M4 7h16M10 4h4M7 7l1 13h8l1-13M10 11v5m4-5v5');svg.append(path);trash.append(svg);
  head.append(info,trash);row.append(head);
  const bar=document.createElement('progress');bar.max=item.total>0?item.total:1;if(item.total>0)bar.value=Math.min(item.received,item.total);row.append(bar);
  const actions=el('div',{className:'download-actions'});
  if(item.status==='downloading')actions.append(button(t('Пауза'),()=>invoke('download_action',{id:item.id,action:'pause'})));
  if(item.canResume||item.status==='paused')actions.append(button(t('Продолжить'),()=>invoke('download_action',{id:item.id,action:'resume'})));
  if(item.status==='downloading'||item.status==='paused')actions.append(button(t('Отменить'),()=>invoke('download_action',{id:item.id,action:'cancel'})));
  const open=button(t('Открыть файл'),()=>invoke('download_action',{id:item.id,action:'open'}));open.disabled=!ready;actions.append(open);
  const folder=button(t('Открыть папку'),()=>invoke('download_action',{id:item.id,action:'folder'}));folder.disabled=!item.path||deleted||missing||busy;actions.append(folder);
  if(downloadFinished(item))actions.append(button(t('Убрать из списка'),()=>{state.downloads=state.downloads.filter(d=>d.id!==item.id);renderDownloads()}));
  row.append(actions);box.append(row);
 }
 wrap.append(box);
}
function formatBytes(size){if(!Number.isFinite(size)||size<0)return '—';const units=[t("Б"),t("КБ"),t("МБ"),t("ГБ")];let n=size,i=0;while(n>=1024&&i<units.length-1){n/=1024;i++}return `${i?n.toFixed(1):Math.round(n)} ${units[i]}`}
function makeSelect(values,current,onChange){const select=document.createElement('select');for(const [value,text] of values){const option=document.createElement('option');option.value=value;option.textContent=text;option.selected=value===current;select.append(option)}select.addEventListener('change',()=>Promise.resolve(onChange(select.value)).catch(showError));return select}
function settingRow(parent,title,control){const r=el('label',{className:'setting'});r.append(el('span',{text:title}),control);parent.append(r)}
async function changeSetting(key,value){if(key==='language')await loadLocale(value);state.settings[key]=value;await save('settings',state.settings);if(key==='language'){renderTabs();renderBookmarkViews();renderDownloadProgress();if(panelPages.has(state.page))renderPanelHeader();renderPage()}applyTheme();if(key==='zoom'){await invoke('set_page_zoom',{factor:Number(value)});for(const tab of state.tabs)if(tab.created)tab.zoom=Number(value);renderZoom()}if(key==='forceDark')await invoke('set_force_dark',{enabled:value});if(key==='translationTarget')updateTranslate();if(key==='gxEnabled'||key==='ramLimit'||key==='cpuLimit')syncGX();await applyBounds()}
function renderSettings(){const wrap=section(t("Настройки"),t("Персонализация QuestNet"));const buckets=new Map();const put=(id,node)=>{if(!buckets.has(id))buckets.set(id,[]);buckets.get(id).push(node)};const appearance=card(t("Внешний вид"));const extraAppearance=card(t('Дополнительные настройки'));const accentLabel=el('h4',{className:'settings-caption',text:t('Цвет акцента GX')});appearance.append(accentLabel);const accentGrid=el('div',{className:'accent-grid'});for(const [color,name] of [['#ff2a2a','Crimson'],['#a855f7','Cyber'],['#3b82f6','Electric'],['#10b981','Matrix'],['#f59e0b','Gold'],['#ec4899','Acid'],['#06b6d4','Future'],['#f4f4f5','Monochrome']]){const b=button('',async()=>{await changeSetting('accent',color);renderSettings()},'accent-choice');b.classList.toggle('active',state.settings.accent===color);const dot=el('span',{className:'accent-dot',text:state.settings.accent===color?'✓':''});dot.style.background=color;b.append(dot,el('small',{text:name}));b.setAttribute('aria-label',name);b.setAttribute('aria-pressed',String(state.settings.accent===color));accentGrid.append(b)}appearance.append(accentGrid);const themeLabel=el('h4',{className:'settings-caption',text:t('Тема')});appearance.append(themeLabel);const themeGrid=el('div',{className:'theme-grid'});for(const [value,label] of [['dark','Тёмная'],['light','Светлая'],['system','Системная']]){const b=button(t(label),async()=>{await changeSetting('theme',value);renderSettings()},'theme-choice');b.classList.toggle('active',state.settings.theme===value);b.setAttribute('aria-pressed',String(state.settings.theme===value));themeGrid.append(b)}appearance.append(themeGrid);settingRow(extraAppearance,t("Затемнять страницы"),makeSelect([['off',t("Выключено")],['on',t("Включено")]],state.settings.forceDark?'on':'off',v=>changeSetting('forceDark',v==='on')));settingRow(extraAppearance,t("Размер шрифта интерфейса"),makeSelect([['12',t("Маленький")],['14',t("Обычный")],['16',t("Крупный")],['18',t("Очень крупный")]],String(state.settings.fontSize),v=>changeSetting('fontSize',Number(v))));settingRow(extraAppearance,t("Масштаб сайтов по умолчанию"),makeSelect([['0.75','75 %'],['0.9','90 %'],['1','100 %'],['1.1','110 %'],['1.25','125 %'],['1.5','150 %']],String(state.settings.zoom),v=>changeSetting('zoom',Number(v))));settingRow(extraAppearance,t('Боковая панель'),makeSelect([['on',t('Показывать')],['off',t('Скрыть')]],state.settings.sidebar?'on':'off',v=>changeSetting('sidebar',v==='on')));const wall=document.createElement('input');wall.type='file';wall.accept='image/png,image/jpeg,image/webp';wall.addEventListener('change',async()=>{try{const file=wall.files?.[0];if(!file)return;if(!['image/png','image/jpeg','image/webp'].includes(file.type)||file.size>2*1024*1024)throw Error(t('Обои: PNG, JPEG или WebP не больше 2 МБ'));const data=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onload=()=>resolve(reader.result);reader.onerror=()=>reject(Error(t('Не удалось прочитать изображение')));reader.readAsDataURL(file)});if(!safeWallpaper(data))throw Error(t('Не удалось прочитать изображение'));await changeSetting('wallpaper',data);toast(t('Обои сохранены'))}catch(e){showError(e)}});appearance.append(el('h4',{className:'settings-caption',text:t('Фон главной страницы')}));const backgrounds=el('div',{className:'wallpaper-grid'});for(const [value,label,klass] of [[null,'QUESTNET THEME 1','wallpaper-default'],['none',t('Тёмный минимализм'),'wallpaper-none']]){const b=button(label,async()=>{await changeSetting('wallpaper',value);renderSettings()},'wallpaper-choice '+klass);b.classList.toggle('active',state.settings.wallpaper===value);backgrounds.append(b)}appearance.append(backgrounds);wall.hidden=true;const upload=button(t('Выбрать файл'),()=>wall.click(),'primary');const wallbox=el('div',{className:'wallpaper-upload'});wallbox.append(el('span',{text:t('Загрузить своё фото')}),upload,wall);appearance.append(wallbox);const defaultBrowser=card(t('Браузер по умолчанию'));defaultBrowser.append(el('p',{className:'muted',text:t('Windows сам спрашивает, какой браузер использовать. Откройте настройки и выберите QuestNet для http и https.')}),button(t('Открыть настройки Windows'),()=>invoke('open_default_apps').catch(showError)));put("default",defaultBrowser);put("appearance",appearance);const language=card(t('Язык интерфейса'));const langGrid=el('div',{className:'lang-grid'});for(const [value,label] of [['ru','Русский'],['en','English'],['uk','Українська']]){const b=button('',async()=>{await changeSetting('language',value)},'lang-choice');b.classList.toggle('active',state.settings.language===value);b.append(el('strong',{text:value.toUpperCase()}),el('small',{text:label}));langGrid.append(b)}language.append(langGrid);settingRow(language,t('Язык интерфейса'),makeSelect(supportedLanguages,state.settings.language,v=>changeSetting('language',v)));put("language",language);put("appearance",extraAppearance);const region=card(t("Регион и форматы"));settingRow(region,t("Регион (время и форматы)"),makeSelect(Object.entries(regions).map(([key,value])=>[key,t(value[0])]),state.settings.region,v=>changeSetting('region',v)));const [,locale,timeZone,currency]=regions[state.settings.region]||regions.RU;region.append(el('p',{className:'muted',text:`${t("Часовой пояс")}: ${timeZone} · ${t("Число")}: ${new Intl.NumberFormat(locale).format(12345.67)} · ${t("Валюта")}: ${new Intl.NumberFormat(locale,{style:'currency',currency}).format(1234.56)}`}));put("language",region);const search=card(t("Поиск"));settingRow(search,t("Поисковая система"),makeSelect([['yandex',t("Яндекс")],['google','Google'],['bing','Bing'],['duckduckgo','DuckDuckGo'],['yahoo','Yahoo']],state.settings.search,v=>changeSetting('search',v)));settingRow(search,t('Поисковые подсказки'),makeSelect([['off',t('Выключено')],['on',t('Включено')]],state.settings.suggestions?'on':'off',v=>changeSetting('suggestions',v==='on')));search.append(el('p',{className:'muted',text:t('При включении введённый текст отправляется выбранной поисковой системе.')}));settingRow(search,t('Сервис перевода страниц'),makeSelect([['google','Google Translate'],['yandex','Яндекс Переводчик']],state.settings.translator,v=>changeSetting('translator',v)));settingRow(search,t('Язык перевода страниц'),makeSelect(supportedLanguages,state.settings.translationTarget,v=>changeSetting('translationTarget',v)));search.append(el('p',{className:'muted',text:t('Перевод отправляет адрес страницы выбранному сервису. Страницы с авторизацией могут не переводиться.')}));put("search",search);const performance=card(t("Производительность"));performance.append(el('p',{className:'muted',text:t("WebView2 старается приостанавливать скрытые вкладки; в некоторых случаях приостановка невозможна.")}));settingRow(performance,t("Приостанавливать фоновые вкладки"),makeSelect([['off',t("Выключено")],['on',t("Включено")]],state.settings.freezeInactive?'on':'off',v=>changeSetting('freezeInactive',v==='on')));settingRow(performance,t('Автоматический мини-плеер'),makeSelect([['on',t('Включено')],['off',t('Выключено')]],state.settings.autoPip?'on':'off',v=>changeSetting('autoPip',v==='on')));settingRow(performance,t('Режим экономии (для слабых ПК)'),makeSelect([['auto',t('Автоматически')],['on',t('Включено')],['off',t('Выключено')]],state.settings.liteMode||'auto',async v=>{await changeSetting('liteMode',v);applyLiteMode()}));performance.append(el('p',{className:'muted',text:t('Убирает анимации, размытие и тени в интерфейсе браузера. Автоматически включается на компьютерах с 4 ядрами или меньше.')}),button(t('Открыть Hot Tabs Killer'),()=>goPage('hot')));put("performance",performance);const privacy=card(t("Права сайтов"));for(const [key,label] of [['camera',t("Камера")],['microphone',t("Микрофон")],['geolocation',t("Геолокация")],['notifications',t("Уведомления")]])settingRow(privacy,label,makeSelect([['ask',t("Спрашивать")],['allow',t("Разрешить")],['deny',t("Запретить")]],state.settings[key],v=>changeSetting(key,v)));settingRow(privacy,t("Не беспокоить"),makeSelect([['off',t("Выключено")],['on',t("Включено")]],state.settings.doNotDisturb?'on':'off',v=>changeSetting('doNotDisturb',v==='on')));put("privacy",privacy);const ai=card('QuestAI');ai.append(el('p',{className:'muted',text:t("API-ключ хранится в диспетчере учётных данных Windows. Сообщения отправляются выбранному провайдеру.")}),button(t("Настроить QuestAI"),()=>goPage('ai')));put("ai",ai);const tutorial=card(t("Знакомство с QuestNet"));tutorial.append(button(t("Показать обучение снова"),showTutorial));put("about",tutorial);put("about",aboutCard());layoutSettings(wrap,buckets)}
const settingsCategories=[['appearance','Внешний вид','◐'],['search','Поисковая система','⌕'],['default','Браузер по умолчанию','◈'],['privacy','Конфиденциальность и безопасность','⛨'],['performance','Производительность','⚡'],['language','Языки и регион','文'],['ai','QuestAI','✦'],['about','О QuestNet','ⓘ']];
function aboutCard(){const c=card(t('О QuestNet'));const ver=(document.body.textContent.match(/QuestNet\s+(\d+\.\d+\.\d+)/)||[])[1]||'';const chromium=(navigator.userAgent.match(/Chrome\/([\d.]+)/)||[])[1]||'—';for(const [name,value] of [[t('Версия'),ver||'—'],[t('Движок'),'Chromium '+chromium+' (WebView2)']]){const r=el('div',{className:'setting'});r.append(el('span',{text:name}),el('strong',{text:value}));c.append(r)}return c}
// Chrome-style settings: category list on the left, search on top, one category at a time (or matches from all when searching).
function layoutSettings(wrap,buckets){wrap.classList.add('settings-wide');const head=[...wrap.children];const shell=el('div',{className:'settings-shell'});const nav=el('nav',{className:'settings-nav'});nav.setAttribute('aria-label',t('Разделы настроек'));const main=el('div',{className:'settings-main'});const searchBox=el('div',{className:'settings-searchbar'});const input=el('input',{className:'settings-search'});input.type='search';input.placeholder=t('Поиск в настройках');input.setAttribute('aria-label',t('Поиск в настройках'));searchBox.append(input);const content=el('div',{className:'settings-content'});main.append(searchBox,content);shell.append(nav,main);head.forEach(n=>n.remove());wrap.append(el('h2',{text:t('Настройки')}),shell);
// on/off selects become switches
for(const sel of [...[...buckets.values()].flat().flatMap(n=>[...n.querySelectorAll('select')])]){const vals=[...sel.options].map(o=>o.value);if(vals.length!==2||!vals.includes('on')||!vals.includes('off'))continue;const sw=el('button',{className:'switch'});sw.type='button';sw.setAttribute('role','switch');const paint=()=>{sw.setAttribute('aria-checked',String(sel.value==='on'));sw.classList.toggle('on',sel.value==='on')};paint();sw.addEventListener('click',()=>{sel.value=sel.value==='on'?'off':'on';sel.dispatchEvent(new Event('change'));paint()});const row=sel.closest('.setting');if(row)sw.setAttribute('aria-label',row.querySelector('span')?.textContent||'');sel.hidden=true;sel.after(sw)}
const active=()=>state.settingsTab&&buckets.has(state.settingsTab)?state.settingsTab:'appearance';
const paintNav=()=>{nav.replaceChildren();for(const [id,name,icon] of settingsCategories){if(!buckets.has(id))continue;const b=el('button',{className:'settings-nav-item'});b.type='button';b.append(el('span',{className:'settings-nav-icon',text:icon}),el('span',{text:t(name)}));const on=!input.value.trim()&&active()===id;b.classList.toggle('active',on);if(on)b.setAttribute('aria-current','page');b.addEventListener('click',()=>{state.settingsTab=id;input.value='';paintNav();paintContent()});nav.append(b)}};
const paintContent=()=>{const q=input.value.trim().toLowerCase();content.replaceChildren();if(!q){const id=active();const cat=settingsCategories.find(c=>c[0]===id);content.append(el('h3',{className:'settings-title',text:t(cat[1])}),...buckets.get(id));return}let found=0;for(const [id,name] of settingsCategories){const hits=(buckets.get(id)||[]).filter(n=>n.textContent.toLowerCase().includes(q)||t(name).toLowerCase().includes(q));if(!hits.length)continue;found+=hits.length;content.append(el('h3',{className:'settings-title',text:t(name)}),...hits)}if(!found)content.append(el('p',{className:'muted settings-empty',text:t('Ничего не найдено')}))};
input.addEventListener('input',()=>{paintNav();paintContent()});paintNav();paintContent()}

const aiProviders={openai:{name:'OpenAI',model:'gpt-4o-mini'},gemini:{name:'Google Gemini',model:'gemini-3.5-flash'},anthropic:{name:'Anthropic Claude',model:'claude-sonnet-4-6'},deepseek:{name:'DeepSeek',model:'deepseek-flash'},custom:{name:'OpenAI-compatible API',model:''}};
function aiConfig(){const saved=state.settings.ai||{};const provider=aiProviders[saved.provider]?saved.provider:'openai';return {provider,model:String(saved.models?.[provider]??aiProviders[provider].model),baseUrl:String(saved.baseUrl||'')}}
function renderAI(){
 const wrap=section('QuestAI',t('Помощник QuestNet'));const box=card(t('Режим работы'));wrap.append(box);
 if(!state.aiMode){
  const cfg=aiConfig();
  box.append(el('p',{className:'muted',text:t('Выберите провайдера и модель. Сообщения будут отправляться выбранному сервису; использование API может быть платным.')}));
  const provider=document.createElement('select');provider.className='ai-provider';provider.setAttribute('aria-label',t('Провайдер'));
  for(const [id,value] of Object.entries(aiProviders)){const option=document.createElement('option');option.value=id;option.textContent=value.name;provider.append(option)}provider.value=cfg.provider;
  const model=document.createElement('input');model.className='ai-model';model.placeholder=t('Название модели');model.value=cfg.model;model.maxLength=128;
  const base=document.createElement('input');base.className='ai-base-url';base.type='url';base.placeholder='https://example.com/v1';base.value=cfg.baseUrl;base.maxLength=2048;
  const key=document.createElement('input');key.className='ai-key';key.type='password';key.autocomplete='off';key.placeholder=t('API-ключ OpenAI');
  const saved=el('p',{className:'muted ai-key-status',text:t('Проверка сохранённого ключа…')});
  const modelLabel=el('label',{text:t('Модель')});modelLabel.append(model);
  const baseLabel=el('label',{text:t('HTTPS-адрес OpenAI-совместимого API')});baseLabel.append(base);
  const providerLabel=el('label',{text:t('Провайдер')});providerLabel.append(provider);
  const fields=el('div',{className:'ai-fields'});fields.append(providerLabel,modelLabel,baseLabel,key,saved);box.append(fields);
  const args=()=>({provider:provider.value,baseUrl:provider.value==='custom'?base.value.trim():null});
  let generation=0;
  const check=async()=>{const seq=++generation;baseLabel.hidden=provider.value!=='custom';key.placeholder=t('API-ключ')+' '+aiProviders[provider.value].name;state.hasKey=false;saved.textContent=t('Проверка сохранённого ключа…');try{const has=await invoke('ai_has_key',args());if(seq!==generation)return;state.hasKey=has;saved.textContent=has?t('Ключ сохранён. Оставьте поле пустым, чтобы использовать его.'):t('Для выбранного сервиса ключ ещё не сохранён.')}catch(error){if(seq===generation)saved.textContent=String(error?.message||error)}};
  provider.addEventListener('change',()=>{model.value=String(state.settings.ai?.models?.[provider.value]??aiProviders[provider.value].model);key.value='';check()});base.addEventListener('change',()=>{key.value='';check()});check();
  box.append(el('p',{className:'muted',text:t('Не отправляйте ключ сообщением в чат. Ключ хранится в Windows Credential Manager. Для собственного адреса ключ будет отправлен указанному сервису.')}));
  box.append(button(t('Сохранить и открыть чат'),async()=>{
   const choice=args(), modelName=model.value.trim();if(!modelName)throw Error(t('Введите название модели'));
   if(choice.provider==='custom'){let url;try{url=new URL(choice.baseUrl)}catch{throw Error(t('Укажите корректный HTTPS-адрес API'))}if(url.protocol!=='https:'||url.username||url.password||url.search||url.hash)throw Error(t('Укажите корректный HTTPS-адрес API'))}
   const secret=key.value.trim();if(secret){await invoke('ai_set_key',{...choice,key:secret});key.value=''}else if(!await invoke('ai_has_key',choice))throw Error(t('Введите API-ключ'));
   state.settings.ai={provider:choice.provider,baseUrl:base.value.trim(),models:{...(state.settings.ai?.models||{}),[choice.provider]:modelName}};
   await save('settings',state.settings);state.hasKey=true;state.aiMode='api';renderAI();
  },'primary'));
  box.append(button(t('Удалить сохранённый ключ'),async()=>{await invoke('ai_delete_key',args());key.value='';await check()}));
  box.append(button(t('Продолжить без ключа'),()=>{state.aiMode='bot';renderAI()}));return;
 }
 const cfg=aiConfig();const label=el('p',{className:'muted',text:state.aiMode==='api'?`${aiProviders[cfg.provider].name} · ${cfg.model}`:t('Локальный режим · шаблонные ответы')});
 const change=button(t('Изменить режим или ключ'),()=>{state.aiMode=null;renderAI()});change.disabled=state.aiBusy;box.append(label,change);
 const messages=el('div',{className:'chat-messages'});messages.setAttribute('aria-live','polite');for(const msg of state.aiMessages){messages.append(el('div',{className:`bubble ${msg.role==='user'?'user':msg.role==='error'?'error':'assistant'}`,text:msg.content}))}if(!state.aiMessages.length)messages.append(el('div',{className:'bubble',text:t('Привет! Я QuestAI. Чем могу помочь?')}));box.append(messages);messages.scrollTop=messages.scrollHeight;
 const form=el('form',{className:'chat-form'}),input=document.createElement('input'),send=el('button',{className:'primary',text:t('Отправить')});input.placeholder=t('Напиши сообщение…');input.maxLength=16000;send.type='submit';send.disabled=state.aiBusy;form.append(input,send);box.append(form);
 form.addEventListener('submit',async e=>{e.preventDefault();const text=input.value.trim();if(!text||state.aiBusy)return;input.value='';state.aiMessages.push({role:'user',content:text});state.aiBusy=true;renderAI();try{let answer;if(state.aiMode==='bot')answer=botReply(text);else answer=await invoke('ai_chat',{provider:cfg.provider,baseUrl:cfg.provider==='custom'?cfg.baseUrl:null,model:cfg.model,messages:state.aiMessages.filter(m=>m.role==='user'||m.role==='assistant').slice(-40)});state.aiMessages.push({role:'assistant',content:answer})}catch(err){state.aiMessages.push({role:'error',content:t('Ошибка')+': '+String(err?.message||err)})}finally{state.aiBusy=false;if(state.page==='ai')renderAI()}});
}

async function toggleBookmark(){const t=activeTab();if(!t?.url)return;const index=state.bookmarks.findIndex(x=>x.url===t.url);if(index>=0)state.bookmarks.splice(index,1);else state.bookmarks.unshift({title:t.title,url:t.url});await save('bookmarks',state.bookmarks);renderBookmarkViews()}
let suggestEpoch=0,suggestTimer;
async function hideSuggestions(restore=true){suggestEpoch++;clearTimeout(suggestTimer);$('#suggestions').hidden=true;if(restore&&state.page==='site'&&activeTab()?.created)await invoke('show_tab',{id:state.active})}
async function displaySuggestions(items,epoch){if(epoch!==suggestEpoch||document.activeElement!==elements.address)return;const box=$('#suggestions');box.replaceChildren();if(!items.length){await hideSuggestions(true);return}const r=$('#address-form').getBoundingClientRect();Object.assign(box.style,{left:`${r.left}px`,top:`${r.bottom+4}px`,width:`${r.width}px`});for(const item of items){const b=button(`${item.kind}  ${item.title}`,()=>{hideSuggestions(false);navigate(item.value).catch(showError)},'suggestion');b.setAttribute('role','option');b.addEventListener('mousedown',e=>e.preventDefault());box.append(b)}if(state.page==='site')await invoke('show_tab',{id:null});if(epoch===suggestEpoch)box.hidden=false}
function requestSuggestions(){const query=elements.address.value.trim();clearTimeout(suggestTimer);const epoch=++suggestEpoch;if(!query){hideSuggestions(true).catch(showError);return}const q=query.toLocaleLowerCase();const local=[];for(const item of state.bookmarks){if((item.url+' '+item.title).toLocaleLowerCase().includes(q))local.push({kind:'★',title:item.title||item.url,value:item.url})}for(const item of state.history){if((item.url+' '+item.title).toLocaleLowerCase().includes(q)&&!local.some(x=>x.value===item.url))local.push({kind:'◷',title:item.title||item.url,value:item.url})}if(local.length)displaySuggestions(local.slice(0,8),epoch).catch(showError);else if(!state.settings.suggestions)hideSuggestions(true).catch(showError);if(state.settings.suggestions)suggestTimer=setTimeout(async()=>{try{const remote=await invoke('search_suggestions',{search:state.settings.search,query});if(epoch!==suggestEpoch)return;const combined=[...local.slice(0,5),...remote.map(text=>({kind:'⌕',title:text,value:text}))].slice(0,10);await displaySuggestions(combined,epoch)}catch{if(!local.length&&epoch===suggestEpoch)await hideSuggestions(true)}},300)}
const tutorialCards = () => [
 [t("Вкладки"),t("Кнопка + создаёт вкладку. Нажмите на вкладку, чтобы переключиться, или на крестик, чтобы закрыть её.")],
 [t("Адресная строка"),t("Введите адрес сайта или поисковый запрос и нажмите Enter. Кнопки слева помогают вернуться назад, перейти вперёд и обновить страницу.")],
 [t("Закладки"),t("Нажмите звезду рядом с адресом, чтобы сохранить текущий сайт. Откройте список закладок через боковую панель.")],
 [t("Загрузки"),t("Кнопка «Загрузки» находится справа от адресной строки, рядом с настройками. Там видны файлы и их прогресс.")],
 [t("Расширения"),t("Кнопка «Расширения» находится справа от адресной строки. Устанавливайте только из доверенных источников: подпись CRX не проверяется, совместимость WebView2 ограничена.")],
 [t("Язык и регион"),t("Язык интерфейса и регион выбираются независимо в настройках, без перезапуска.")]
];
async function showTutorial(){state.tutorialStep=0;await invoke('show_tab',{id:null});$('#tutorial-overlay').hidden=false;renderTutorial()}
function renderTutorial(){const [title,text]=tutorialCards()[state.tutorialStep];$('#tutorial-step').textContent=`${t('ЗНАКОМСТВО')} · ${state.tutorialStep+1} / ${tutorialCards().length}`;$('#tutorial-title').textContent=title;$('#tutorial-text').textContent=text;$('#tutorial-next').textContent=state.tutorialStep===tutorialCards().length-1?t("Готово"):t("Далее")}
async function closeTutorial(){$('#tutorial-overlay').hidden=true;await save('firstRunComplete',true);await updatePage()}

async function init(){if(!tauri?.core){elements.page.textContent=t("Для запуска необходима оболочка Tauri.");return}
 setupWindowControls();setupTabReordering();const firstRunComplete=await load('firstRunComplete',false);
 state.settings={...state.settings,...await load('settings',{})};if(!state.settings.sidebarRestored){state.settings.sidebar=true;state.settings.sidebarRestored=true;await save('settings',state.settings)}state.bookmarks=await load('bookmarks',[]);state.history=await load('history',[]);state.quickLinks=await load('quickLinks',[{name:'YouTube',url:'https://youtube.com/'},{name:'Google',url:'https://google.com/'},{name:'Gmail',url:'https://mail.google.com/'},{name:'GitHub',url:'https://github.com/'}]);await loadLocale(state.settings.language||'ru');
 const session=await load('session',null);if(session&&Array.isArray(session.tabs)){const seen=new Set();const restored=session.tabs.filter(t=>Number.isSafeInteger(t.id)&&t.id>0&&t.id<1000000&&!seen.has(t.id)&&(seen.add(t.id),true)&&(t.url===null||typeof t.url==='string'&&/^https?:\/\//i.test(t.url))).slice(0,256).map(tab=>({id:tab.id,url:tab.url,title:String(tab.title||t("Новая вкладка")).slice(0,256),created:false}));if(restored.length){state.tabs=restored;state.active=restored.some(t=>t.id===session.active)?session.active:restored[0].id;state.nextId=Math.max(...restored.map(t=>t.id))+1}}
 applyTheme();renderTabs();renderBookmarkViews();renderPage();
 // Returning from the mini window must select its owning tab without
 // automatically detaching the tab that was previously selected.
 let returningPip=false;
 await tauri.event.listen('mini-player-return-requested',async event=>{
  const id=event.payload;if(returningPip||!Number.isSafeInteger(id)||id<=0)return;
  returningPip=true;tabSwitching++;
  try{
   await pipQueue;
   if(pipOwner!==id||!state.tabs.some(tab=>tab.id===id))return;
   const result=await pipAction(id,'exit',true);
   if(result!=='exited')return;
   if(!state.tabs.some(tab=>tab.id===id))return;
   await activate(id,{skipAutoPip:true});
   await appWindow.unminimize();await appWindow.setFocus();
  }catch(error){showError(error)}finally{tabSwitching--;returningPip=false}
 });
 await tauri.event.listen('mini-player-closed',event=>{if(pipOwner===event.payload)pipOwner=null;applyBounds().catch(showError)});
 await tauri.event.listen('mini-player-error',event=>toast(event.payload));
 await tauri.event.listen('questnet-window-focus',event=>{if(event.payload&&!tabSwitching&&state.page==='site'&&pipOwner===state.active)restorePipFor(state.active).catch(()=>{})});
 await tauri.event.listen('site-fullscreen',event=>{fullscreenQueue=fullscreenQueue.then(()=>processSiteFullscreen(event.payload)).catch(showError)});
 await tauri.event.listen('fullscreen-error',event=>toast(event.payload));
 await tauri.event.listen('tab-zoom',event=>{const {id,factor}=event.payload||{};const tab=state.tabs.find(t=>t.id===id);if(tab&&Number.isFinite(factor)&&factor>0){tab.zoom=factor;if(id===state.active)renderZoom()}});
 await tauri.event.listen('tab-zoom-error',event=>toast(event.payload));
 // In-page (History API) address changes: keep the address, history and saved session current,
 // but never touch the mini-player — the video element usually survives the change (e.g. autoplay of the next video).
 await tauri.event.listen('tab-url',async event=>{const {id,url}=event.payload;const tab=state.tabs.find(t=>t.id===id);if(!tab||typeof url!=='string'||tab.url===url)return;tab.url=url;try{tab.title=new URL(url).hostname}catch{tab.title=url}if(id===state.active&&state.page==='site')elements.address.value=url;clearTimeout(sessionTimer);sessionTimer=setTimeout(()=>saveSession().catch(()=>{}),700);renderTabs();renderBookmarkViews();state.history=[{url,title:tab.title},...state.history.filter(x=>x.url!==url)].slice(0,300);await save('history',state.history)});
 await tauri.event.listen('tab-navigation',async event=>{const {id,url}=event.payload;const tab=state.tabs.find(t=>t.id===id);if(!tab)return;if(pipOwner===id){/* Sites change the address in-page (e.g. autoplay of the next video); only a page that really lost the video ends the mini-player. */let alive='gone';try{await pipQueue;alive=await invoke('video_pip',{id,action:'alive'})}catch{}if(alive!=='alive')await restorePipFor(id)}tab.url=url;try{tab.title=new URL(url).hostname}catch{tab.title=url}if(id===state.active&&state.page==='site')elements.address.value=url;clearTimeout(sessionTimer);sessionTimer=setTimeout(()=>saveSession().catch(()=>{}),700);renderTabs();renderBookmarkViews();state.history=[{url,title:tab.title},...state.history.filter(x=>x.url!==url)].slice(0,300);await save('history',state.history)});
 let downloadTimer;await tauri.event.listen('download-update',event=>{const item=event.payload;const index=state.downloads.findIndex(d=>d.id===item.id),previous=index<0?null:state.downloads[index];if(index<0)state.downloads.unshift(item);else state.downloads[index]=item;renderDownloadProgress();if(!previous&&item.status==='downloading'||item.status==='done'&&previous?.status!=='done'||item.status==='interrupted'&&previous?.status!=='interrupted')showDownloadNotice(item);if(state.page==='downloads'){clearTimeout(downloadTimer);downloadTimer=setTimeout(renderDownloads,150)}});
 await tauri.event.listen('download-drag-finished',event=>{if(event.payload?.sourceMissing){unavailableDownloads.add(event.payload.id);if(state.page==='downloads')renderDownloads()}});
 setupDownloadDrag();$('#download-notice-close').addEventListener('click',hideDownloadNotice);$('#download-notice-list').addEventListener('click',()=>{hideDownloadNotice();if(state.page!=='downloads')goPage('downloads').catch(showError)});$('#download-notice-open').addEventListener('click',()=>{const id=noticeDownload;if(id!=null&&!deletedDownloads.has(id)&&!unavailableDownloads.has(id))invoke('download_action',{id,action:'open'}).catch(showError);hideDownloadNotice()});
 await tauri.event.listen('download-error',event=>toast(event.payload));
 await tauri.event.listen('permission-error',event=>toast(event.payload));
 await tauri.event.listen('page-theme-error',event=>toast(event.payload));
 await tauri.event.listen('extensions-list',event=>{state.extensions=Array.isArray(event.payload)?event.payload:[];state.extensionsLoaded=true;state.extensionError='';renderExtensionShortcuts();if(state.page==='extensions')renderExtensions()});
 await tauri.event.listen('store-install-request',event=>{const {tab,id}=event.payload||{};if(state.page==='site'&&state.active===tab&&typeof id==='string')installStoreById(id).catch(showError)});
 await tauri.event.listen('extension-popup-error',event=>reportExtensionPopupError(event.payload));
 await tauri.event.listen('extension-popup-stage',event=>console.info('[QuestNet popup native]',event.payload));
 await tauri.event.listen('extension-removed',event=>{const id=String(event.payload?.id||''),name=state.removing?.[id];if(state.removing)delete state.removing[id];openFeedbackTab(name).catch(showError)});
 await tauri.event.listen('extension-installed',event=>{toast('WebView2 установил расширение: '+String(event.payload?.id||''))});
 await tauri.event.listen('extensions-error',event=>{state.extensionError=event.payload;if(state.page==='extensions')renderExtensions();else toast(event.payload)});
 await tauri.event.listen('extensions-changed',()=>invoke('extension_refresh').catch(showError));
 await tauri.event.listen('tab-language',event=>{const tab=state.tabs.find(t=>t.id===event.payload.id);if(tab){tab.language=event.payload.language;if(tab.id===state.active)updateTranslate()}});
 await tauri.event.listen('tab-title',event=>{const tab=state.tabs.find(t=>t.id===event.payload.id);if(tab&&event.payload.title){tab.title=String(event.payload.title).slice(0,256);renderTabs()}});
 await tauri.event.listen('open-site-tab',async event=>{try{await openExternal(event.payload)}catch(err){showError(err)}});
 elements.address.addEventListener('input',requestSuggestions);elements.address.addEventListener('focus',requestSuggestions);elements.address.addEventListener('blur',()=>setTimeout(()=>hideSuggestions(true).catch(showError),150));elements.address.addEventListener('keydown',e=>{if(e.key==='Escape')hideSuggestions(true).catch(showError)});
 let pendingTranslation=null;$('#translate').addEventListener('click',async()=>{const tab=activeTab();if(!tab?.url||!tab.language)return;const target=(state.settings.translationTarget||'ru').split('-')[0];const service=state.settings.translator;const u=new URL(service==='yandex'?'https://translate.yandex.com/translate':'https://translate.google.com/translate');u.searchParams.set('url',tab.url);if(service==='yandex')u.searchParams.set('lang',`${tab.language}-${target}`);else{u.searchParams.delete('url');u.searchParams.set('u',tab.url);u.searchParams.set('sl','auto');u.searchParams.set('tl',target)}pendingTranslation=u.href;try{await invoke('show_tab',{id:null});$('#translation-confirm').hidden=false}catch(error){showError(error)}});$('#translation-cancel').addEventListener('click',async()=>{pendingTranslation=null;$('#translation-confirm').hidden=true;try{await updatePage()}catch(error){showError(error)}});$('#translation-go').addEventListener('click',()=>{const url=pendingTranslation;pendingTranslation=null;$('#translation-confirm').hidden=true;if(url)navigate(url).catch(showError)});
 $('#panel-close').addEventListener('click',()=>closePanel().catch(showError));$('#panel-host').addEventListener('click',e=>{if(e.target===e.currentTarget)closePanel().catch(showError)});
 $('#tabs-track').addEventListener('wheel',e=>{const track=e.currentTarget;if(track.scrollWidth>track.clientWidth&&Math.abs(e.deltaY)>Math.abs(e.deltaX)){track.scrollLeft+=e.deltaY;e.preventDefault()}},{passive:false});
 $('#zoom-out').addEventListener('click',()=>changeTabZoom(-1));$('#zoom-in').addEventListener('click',()=>changeTabZoom(1));$('#zoom-reset').addEventListener('click',()=>changeTabZoom(0));
 // Native WebView2 handles Ctrl+wheel over the site; the shell handles it
 // only over its own chrome, never both for the same event.
 document.addEventListener('wheel',event=>{if(event.ctrlKey&&!event.altKey&&!event.metaKey&&event.deltaY&&state.page==='site'&&activeTab()?.created){event.preventDefault();changeTabZoom(event.deltaY<0?1:-1)}},{passive:false});
 $('#add-tab').addEventListener('click',()=>addTab().catch(showError));$('#bookmark').addEventListener('click',()=>toggleBookmark().catch(showError));$('#address-form').addEventListener('submit',e=>{e.preventDefault();navigate(elements.address.value).catch(showError)});
 for(const b of document.querySelectorAll('[data-page]'))b.addEventListener('click',()=>goPage(b.dataset.page).catch(showError));for(const b of document.querySelectorAll('[data-nav]'))b.addEventListener('click',()=>{const t=activeTab();if(t?.created)invoke('tab_action',{id:t.id,action:b.dataset.nav}).catch(showError)});
 const systemTheme=matchMedia('(prefers-color-scheme: light)');systemTheme.addEventListener?.('change',()=>{if(state.settings.theme==='system'){applyTheme();if(state.page==='home')renderHome()}});
 syncGX();window.setInterval(updateClock,1000);window.setInterval(sampleResources,5000);let resizeTimer;window.addEventListener('resize',()=>{clearTimeout(resizeTimer);resizeTimer=setTimeout(()=>{applyBounds().catch(showError);refreshWindowState()},60)});
 $('#gx-toggle').addEventListener('click',async()=>{const panel=$('#gx-panel');panel.hidden=!panel.hidden;$('#sidebar').classList.toggle('gx-open',!panel.hidden);try{await applyBounds()}catch(error){showError(error)}});for(const [selector,key] of [['#gx-ram','ramLimit'],['#gx-cpu','cpuLimit']])$(selector).addEventListener('change',e=>changeSetting(key,Number(e.target.value)).catch(showError));$('#gx-enabled').addEventListener('change',e=>changeSetting('gxEnabled',e.target.checked).then(sampleResources).catch(showError));
 $('#tutorial-skip').addEventListener('click',()=>closeTutorial().catch(showError));$('#tutorial-next').addEventListener('click',()=>{if(state.tutorialStep<tutorialCards().length-1){state.tutorialStep++;renderTutorial()}else closeTutorial().catch(showError)});
 await activate(state.active);if(!firstRunComplete)await showTutorial();
 try{const launched=await invoke('launch_url');if(launched)await openExternal(launched)}catch(err){console.info('launch url',err)}
 document.addEventListener('keydown',e=>{if(e.key==='Escape'&&panelPages.has(state.page)&&$('#tutorial-overlay').hidden&&$('#translation-confirm').hidden){e.preventDefault();closePanel().catch(showError);return}if(!e.ctrlKey)return;switch(e.key.toLowerCase()){case 't':e.preventDefault();addTab().catch(showError);break;case 'w':e.preventDefault();closeTab(state.active).catch(showError);break;case 'l':e.preventDefault();elements.address.focus();elements.address.select();break;case 'h':e.preventDefault();goPage('history').catch(showError);break;case 'j':e.preventDefault();goPage('downloads').catch(showError);break;case 'd':e.preventDefault();toggleBookmark().catch(showError);break}});
}
init().catch(showError);
