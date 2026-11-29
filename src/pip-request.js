(async (probe) => {
  const key = '__questnetMiniPlayerV1';
  if (window[key]?.video?.isConnected) return 'already';
  const candidates = [...document.querySelectorAll('video')].filter(video => {
    const rect = video.getBoundingClientRect();
    return !video.paused && !video.ended && !video.disablePictureInPicture && video.readyState >= 2 && video.videoWidth > 0 && video.videoHeight > 0 && rect.width >= 40 && rect.height >= 40;
  }).sort((a, b) => {
    const x = a.getBoundingClientRect(), y = b.getBoundingClientRect();
    return y.width * y.height - x.width * x.height;
  });
  const video = candidates[0];
  if (!video) return 'none';
  if (probe) return 'found';
  const changes = [], listeners = [];
  let host = null, hideScrollbars = null;
  const set = (element, property, value) => {
    const style = element.style;
    changes.push([element, property, style.getPropertyValue(property), style.getPropertyPriority(property)]);
    style.setProperty(property, value, 'important');
  };
  const apply = (el, props) => { for (const [k,v] of Object.entries(props)) el.style.setProperty(k,v,'important'); return el; };
  const on = (el, name, handler) => { el.addEventListener(name,handler); listeners.push([el,name,handler]); };
  const originalControls = video.controls;
  const bridge = action => { try { window.chrome?.webview?.postMessage('questnet-mini:'+action); } catch (_) {} };
  try {
    for (let element = video; element?.parentElement; element = element.parentElement) {
      for (const sibling of element.parentElement.children) if (sibling !== element) set(sibling, 'visibility', 'hidden');
      if (element !== video) {
        for (const [prop, value] of [['transform','none'],['filter','none'],['perspective','none'],['contain','none'],['clip-path','none'],['overflow','hidden'],['position','static'],['background','transparent'],['border','0'],['box-shadow','none'],['z-index','auto'],['will-change','auto'],['opacity','1'],['visibility','visible']]) set(element, prop, value);
      }
    }
    // Do not let the original webpage produce a scroll bar in the floating window.
    for (const el of [document.documentElement, document.body]) if (el) {
      set(el,'overflow','hidden'); set(el,'margin','0'); set(el,'padding','0');
      set(el,'width','100%'); set(el,'height','100%'); set(el,'background','#09090c');
    }
    for (const [prop,value] of [['position','fixed'],['top','0'],['left','0'],['right','auto'],['bottom','auto'],['width','100vw'],['height','100vh'],['max-width','none'],['max-height','none'],['min-width','0'],['min-height','0'],['margin','0'],['padding','0'],['border','0'],['transform','none'],['object-fit','contain'],['background','#09090c'],['visibility','visible'],['opacity','1'],['z-index','2147483645']]) set(video,prop,value);
    // Prevent website scrollbar/pseudo-element overlays in addition to the
    // WebView2 DevTools scrollbar setting. This style is removed on restore.
    hideScrollbars=document.createElement('style');
    hideScrollbars.textContent='*::-webkit-scrollbar { display:none !important; width:0 !important; height:0 !important } html,body { scrollbar-width:none !important } *::before,*::after { visibility:hidden !important }';
    (document.head||document.documentElement).appendChild(hideScrollbars);
    video.controls = false;
    host = apply(document.createElement('div'), {position:'fixed',inset:'0',width:'100vw',height:'100vh',margin:'0',padding:'0',border:'0',visibility:'visible',opacity:'1',display:'block','pointer-events':'none','z-index':'2147483647'});
    host.id='questnet-miniplayer-controls';
    const root = host.attachShadow({mode:'closed'});
    const add = (parent,tag,props) => { const el=document.createElement(tag); apply(el,props);parent.appendChild(el);return el; };
    const panel = add(root,'div',{position:'absolute',inset:'0','font-family':'Segoe UI, sans-serif',color:'#fff','pointer-events':'auto',cursor:'move','box-sizing':'border-box'});
    const bar = add(panel,'div',{position:'absolute',top:'0',left:'0',right:'0',height:'52px',display:'flex','align-items':'center',gap:'6px',padding:'0 10px 8px 14px','box-sizing':'border-box',background:'linear-gradient(to bottom,rgba(0,0,0,.82),transparent)','pointer-events':'auto',cursor:'move'});
    add(bar,'span',{flex:'1'});
    const button = (parent,title,text) => { const b=add(parent,'button',{appearance:'none',border:'0',outline:'0',padding:'0',margin:'0',display:'flex','align-items':'center','justify-content':'center',width:'34px',height:'34px','border-radius':'50%',background:'rgba(20,20,25,.62)',color:'#fff',cursor:'pointer','font-family':'Segoe UI, sans-serif','font-size':'19px','line-height':'1','pointer-events':'auto'});b.type='button';b.title=title;b.setAttribute('aria-label',title);b.textContent=text; return b; };
    const back=button(bar,'Вернуть видео во вкладку','↗'),close=button(bar,'Закрыть мини-плеер и вернуть видео','×');
    const center=add(panel,'div',{position:'absolute',top:'50%',left:'50%',transform:'translate(-50%,-50%)','pointer-events':'auto'});
    const play=button(center,'Пауза','❚❚');apply(play,{width:'54px',height:'54px','font-size':'20px',background:'rgba(10,10,14,.72)','box-shadow':'0 2px 14px #0008'});
    const bottom=add(panel,'div',{position:'absolute',left:'0',right:'0',bottom:'0',padding:'24px 15px 12px',display:'flex','align-items':'center',gap:'10px',background:'linear-gradient(to top,rgba(0,0,0,.86),transparent)','pointer-events':'auto','box-sizing':'border-box'});
    const mute=button(bottom,'Выключить звук','');apply(mute,{width:'30px',height:'30px'});
    const drawVolume = () => {
      while(mute.firstChild)mute.firstChild.remove();
      const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg');
      for(const [k,v] of Object.entries({viewBox:'0 0 24 24',width:'19',height:'19',fill:'none',stroke:'currentColor','stroke-width':'2','stroke-linecap':'round','stroke-linejoin':'round'}))svg.setAttribute(k,v);
      const speaker=document.createElementNS(ns,'path');speaker.setAttribute('d','M3 9v6h4l5 4V5L7 9H3z');svg.appendChild(speaker);
      const wave=document.createElementNS(ns,'path');wave.setAttribute('d',video.muted||video.volume===0?'M16 9l5 6m0-6l-5 6':'M16 8c2 2 2 6 0 8m3-11c4 4 4 10 0 14');svg.appendChild(wave);mute.appendChild(svg);
    };
    const seek=add(bottom,'input',{appearance:'auto',flex:'1','min-width':'0',height:'4px',margin:'0',padding:'0',cursor:'pointer','accent-color':'#fff'});seek.type='range';seek.min='0';seek.max='1000';seek.value='0';seek.setAttribute('aria-label','Позиция видео');
    const time=add(bottom,'span',{'font-size':'11px','font-variant-numeric':'tabular-nums',color:'#eee','white-space':'nowrap','min-width':'40px'});
    
    const fmt = n => {if (!Number.isFinite(n)) return 'LIVE'; n=Math.max(0,Math.floor(n));return `${Math.floor(n/60)}:${String(n%60).padStart(2,'0')}`;};
    const update = () => {
      const paused=video.paused;play.textContent=paused?'▶':'❚❚';play.title=paused?'Воспроизвести':'Пауза';play.setAttribute('aria-label',play.title);
      drawVolume();mute.title=video.muted?'Включить звук':'Выключить звук';mute.setAttribute('aria-label',mute.title);
      const duration=video.duration;seek.disabled=!Number.isFinite(duration)||duration<=0;seek.style.setProperty('visibility',seek.disabled?'hidden':'visible','important');seek.value=seek.disabled?'0':String(Math.max(0,Math.min(1000,video.currentTime/duration*1000)));time.textContent=fmt(video.currentTime)+(Number.isFinite(duration)?' / '+fmt(duration):' · LIVE');
    };
    const toggle = () => {if(video.paused){const p=video.play();if(p?.catch)p.catch(()=>{});}else video.pause();update();};
    on(play,'click',toggle);on(mute,'click',()=>{video.muted=!video.muted;update();});
    on(seek,'input',()=>{if(Number.isFinite(video.duration)&&video.duration>0)video.currentTime=Number(seek.value)/1000*video.duration;update();});
    for(const name of ['play','pause','ended','timeupdate','durationchange','volumechange'])on(video,name,update);
    on(back,'click',()=>bridge('close'));on(close,'click',()=>bridge('close'));
    const edgeAt = (x,y) => {
      const n=y<10,s=y>window.innerHeight-10,w=x<10,e=x>window.innerWidth-10;
      return n?(w?'nw':e?'ne':'n'):s?(w?'sw':e?'se':'s'):w?'w':e?'e':'';
    };
    // This capture handler covers the video and the full frame, not just a tiny
    // title bar. The host tracks the physical mouse until button release.
    const mouseDown = event => {
      if(event.button!==0)return;
      // Closed shadow roots hide button nodes from document-level composedPath.
      if(event.currentTarget===document && event.target===host)return;
      const path=event.composedPath?.()||[];
      if(path.some(node=>node.tagName==='BUTTON'||node.tagName==='INPUT'))return;
      const edge=edgeAt(event.clientX,event.clientY);
      event.preventDefault();event.stopPropagation();bridge(edge?'resize-'+edge:'drag');
    };
    document.addEventListener('mousedown',mouseDown,true);listeners.push([document,'mousedown',mouseDown,true]);
    root.addEventListener('mousedown',mouseDown,true);listeners.push([root,'mousedown',mouseDown,true]);
    const cursor = event => {
      const edge=edgeAt(event.clientX,event.clientY);
      const cursors={n:'ns-resize',s:'ns-resize',e:'ew-resize',w:'ew-resize',ne:'nesw-resize',sw:'nesw-resize',nw:'nwse-resize',se:'nwse-resize'};
      for(const el of [video,panel,bar,bottom])el.style.setProperty('cursor',cursors[edge]||'move','important');
    };
    set(video,'cursor','move');on(document,'mousemove',cursor);
    // Show controls only while hovering the window, like a video mini-player.
    const show = () => {for(const el of [bar,center,bottom]){el.style.setProperty('opacity','1','important');el.style.setProperty('pointer-events','auto','important');}};
    const hide = () => {if(!video.paused)for(const el of [bar,center,bottom]){el.style.setProperty('opacity','0','important');el.style.setProperty('pointer-events','none','important');}};
    for(const el of [bar,center,bottom])el.style.setProperty('transition','opacity .18s ease','important');
    on(document,'mousemove',show);on(document,'mouseleave',hide);
    document.body.appendChild(host);update();
    window[key] = {video, changes, originalControls, host, hideScrollbars, listeners};
    return 'started';
  } catch (_) {
    host?.remove(); hideScrollbars?.remove(); for(const [el,name,fn,capture] of listeners)el.removeEventListener(name,fn,capture);
    for (const [element, prop, value, priority] of changes.reverse()) { if (value) element.style.setProperty(prop,value,priority); else element.style.removeProperty(prop); }
    video.controls = originalControls;
    return 'rejected';
  }
})(false)
