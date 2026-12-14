(async (probe, playingOnly) => {
  const key = '__questnetMiniPlayerV1';
  if (window[key]?.video?.isConnected) return 'already';
  // Videos may live inside open shadow roots (web components); the site's own
  // disablePictureInPicture flag is irrelevant because this is not the browser PiP API.
  const allVideos = (root, out = []) => {
    for (const element of root.querySelectorAll('*')) {
      if (element.tagName === 'VIDEO') out.push(element);
      if (element.shadowRoot) allVideos(element.shadowRoot, out);
    }
    return out;
  };
  const usable = video => { const rect = video.getBoundingClientRect(); return !video.ended && video.readyState >= 2 && video.videoWidth > 0 && video.videoHeight > 0 && rect.width >= 40 && rect.height >= 40; };
  // Playing videos first, then paused ones; larger videos first inside each group.
  const candidates = allVideos(document).filter(v => usable(v) && (!playingOnly || !v.paused)).sort((a, b) => {
    const x = a.getBoundingClientRect(), y = b.getBoundingClientRect();
    return (a.paused - b.paused) || (y.width * y.height - x.width * x.height);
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
    const parentOf = node => node.parentElement || node.parentNode?.host || null;
    for (let element = video; element && element !== document.documentElement; element = parentOf(element)) {
      const container = element.parentNode;
      if (!container) break;
      for (const sibling of container.children || []) if (sibling !== element) set(sibling, 'visibility', 'hidden');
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
    // Invisible resize zones; dragging any of them scales the whole window proportionally.
    const edges = new Map();
    for (const [name, css, cursor] of [
      ['n',{top:'0',left:'12px',right:'12px',height:'6px'},'ns-resize'],['s',{bottom:'0',left:'12px',right:'12px',height:'6px'},'ns-resize'],
      ['w',{left:'0',top:'12px',bottom:'12px',width:'6px'},'ew-resize'],['e',{right:'0',top:'12px',bottom:'12px',width:'6px'},'ew-resize'],
      ['nw',{top:'0',left:'0',width:'12px',height:'12px'},'nwse-resize'],['se',{bottom:'0',right:'0',width:'12px',height:'12px'},'nwse-resize'],
      ['ne',{top:'0',right:'0',width:'12px',height:'12px'},'nesw-resize'],['sw',{bottom:'0',left:'0',width:'12px',height:'12px'},'nesw-resize']
    ]) edges.set(add(panel,'div',{position:'absolute',...css,cursor,'z-index':'5','pointer-events':'auto'}), name);
    const center=add(panel,'div',{position:'absolute',top:'50%',left:'50%',transform:'translate(-50%,-50%)','pointer-events':'auto'});
    const play=button(center,'Пауза','❚❚');apply(play,{width:'54px',height:'54px','font-size':'20px',background:'rgba(10,10,14,.72)','box-shadow':'0 2px 14px #0008'});
    const bottom=add(panel,'div',{position:'absolute',left:'0',right:'0',bottom:'0',padding:'24px 15px 12px',display:'flex','align-items':'center',gap:'10px',background:'linear-gradient(to top,rgba(0,0,0,.86),transparent)','pointer-events':'auto','box-sizing':'border-box'});
    // A continuous hover target joins the button and the popup, so moving
    // upward to the slider cannot close it halfway through the gesture.
    const volumeBox=add(bottom,'div',{position:'relative',width:'30px',height:'30px',flex:'0 0 30px'});
    const mute=button(volumeBox,'Выключить звук','');apply(mute,{width:'30px',height:'30px'});
    const volumePopup=add(volumeBox,'div',{position:'absolute',bottom:'100%',left:'-4px',width:'38px',height:'108px',padding:'8px 0','box-sizing':'border-box',display:'flex','justify-content':'center','align-items':'center',background:'rgba(20,20,25,.9)','border-radius':'12px',opacity:'0','pointer-events':'none',transition:'opacity .18s ease, transform .18s ease',transform:'translateY(5px)'});
    const volume=add(volumePopup,'input',{appearance:'auto','writing-mode':'vertical-lr',direction:'rtl',width:'20px',height:'82px',margin:'0',padding:'0',cursor:'pointer','accent-color':'#fff'});
    volume.type='range';volume.min='0';volume.max='100';volume.step='1';volume.setAttribute('aria-label','Громкость видео');
    const openVolume=()=>apply(volumePopup,{opacity:'1',transform:'translateY(0)','pointer-events':'auto'});
    const closeVolume=()=>apply(volumePopup,{opacity:'0',transform:'translateY(5px)','pointer-events':'none'});
    on(volumeBox,'mouseenter',openVolume);on(volumeBox,'mouseleave',closeVolume);
    on(volumeBox,'focusin',openVolume);on(volumeBox,'focusout',event=>{if(!volumeBox.contains(event.relatedTarget))closeVolume();});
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
      volume.value=String(Math.round((video.muted?0:video.volume)*100));
      drawVolume();mute.title=video.muted?'Включить звук':'Выключить звук';mute.setAttribute('aria-label',mute.title);
      const duration=video.duration;seek.disabled=!Number.isFinite(duration)||duration<=0;seek.style.setProperty('visibility',seek.disabled?'hidden':'visible','important');seek.value=seek.disabled?'0':String(Math.max(0,Math.min(1000,video.currentTime/duration*1000)));time.textContent=fmt(video.currentTime)+(Number.isFinite(duration)?' / '+fmt(duration):' · LIVE');
    };
    const toggle = () => {if(video.paused){const p=video.play();if(p?.catch)p.catch(()=>{});}else video.pause();update();};
    on(play,'click',toggle);on(mute,'click',()=>{video.muted=!video.muted;update();});
    on(volume,'input',()=>{video.volume=Number(volume.value)/100;if(video.volume>0)video.muted=false;update();});
    on(seek,'input',()=>{if(Number.isFinite(video.duration)&&video.duration>0)video.currentTime=Number(seek.value)/1000*video.duration;update();});
    for(const name of ['play','pause','ended','timeupdate','durationchange','volumechange'])on(video,name,update);
    on(back,'click',()=>bridge('return'));on(close,'click',()=>bridge('close'));
    // This capture handler covers the video and the full frame, not just a tiny
    // title bar. The host tracks the physical mouse until button release.
    const mouseDown = event => {
      if(event.button!==0)return;
      // Closed shadow roots hide button nodes from document-level composedPath.
      if(event.currentTarget===document && event.target===host)return;
      const path=event.composedPath?.()||[];
      const handle=path.find(node=>edges.has(node));
      if(handle){event.preventDefault();event.stopPropagation();bridge('resize-'+edges.get(handle));return;}
      if(path.some(node=>node===volumeBox||node.tagName==='BUTTON'||node.tagName==='INPUT'))return;
      event.preventDefault();event.stopPropagation();bridge('drag');
    };
    // Tell the native window the video's proportions (vertical videos get a vertical window).
    let lastAspect='';
    const reportAspect=()=>{if(video.videoWidth>0&&video.videoHeight>0){const a=video.videoWidth+':'+video.videoHeight;if(a!==lastAspect){lastAspect=a;bridge('aspect:'+a);}}};
    on(video,'loadedmetadata',reportAspect);on(video,'resize',reportAspect);reportAspect();
    // The native window does not exist yet during the first call, so repeat shortly after it opens.
    for(const delay of [250,700,1500,3000]) setTimeout(()=>{lastAspect='';reportAspect();},delay);
    document.addEventListener('mousedown',mouseDown,true);listeners.push([document,'mousedown',mouseDown,true]);
    root.addEventListener('mousedown',mouseDown,true);listeners.push([root,'mousedown',mouseDown,true]);
    set(video,'cursor','move');
    // Show controls only while hovering the window, like a video mini-player.
    let hovering = false;
    const visible = () => {for(const el of [bar,center,bottom]){el.style.setProperty('opacity','1','important');el.style.setProperty('pointer-events','auto','important');}};
    const hide = () => {if(!video.paused)for(const el of [bar,center,bottom]){el.style.setProperty('opacity','0','important');el.style.setProperty('pointer-events','none','important');}};
    const show = () => {hovering=true;visible();};
    const leave = () => {hovering=false;hide();};
    for(const el of [bar,center,bottom])el.style.setProperty('transition','opacity .18s ease','important');
    on(document,'mouseenter',show);on(document,'mousemove',show);on(document,'mouseleave',leave);
    on(video,'play',()=>{if(!hovering)hide();});on(video,'pause',visible);
    document.body.appendChild(host);update();
    // Opening under an idle cursor does not produce a mouseleave event.
    // Start hidden while playing; the first hover makes the controls usable.
    hide();
    window[key] = {video, changes, originalControls, host, hideScrollbars, listeners};
    return 'started';
  } catch (_) {
    host?.remove(); hideScrollbars?.remove(); for(const [el,name,fn,capture] of listeners)el.removeEventListener(name,fn,capture);
    for (const [element, prop, value, priority] of changes.reverse()) { if (value) element.style.setProperty(prop,value,priority); else element.style.removeProperty(prop); }
    video.controls = originalControls;
    return 'rejected';
  }
})(false,false)
