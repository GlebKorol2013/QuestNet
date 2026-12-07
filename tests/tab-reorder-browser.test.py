"""Optional Chromium/CDP smoke test. Requires chromium and websocket-client.
Run from any directory after Cargo has fetched the Tauri sources:
    python tests/tab-reorder-browser.test.py
Uses an isolated temporary Chromium profile and only locally served fixtures.
"""
import http.server, socketserver, threading, subprocess, tempfile, time, json, urllib.request, pathlib, websocket, shutil, socket
root=str(pathlib.Path(__file__).resolve().parents[1]/'src')
class Quiet(http.server.SimpleHTTPRequestHandler):
 def __init__(self,*a,**kw):super().__init__(*a,directory=root,**kw)
 def log_message(self,*a):pass
server=socketserver.TCPServer(('127.0.0.1',0),Quiet);threading.Thread(target=server.serve_forever,daemon=True).start()
sock=socket.socket();sock.bind(('127.0.0.1',0));debug_port=sock.getsockname()[1];sock.close()
profile=tempfile.mkdtemp(prefix='questnet-tabs-chromium-');proc=subprocess.Popen(['chromium','--headless=new','--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--remote-debugging-port='+str(debug_port),'--remote-allow-origins=*','--user-data-dir='+profile,'about:blank'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
try:
 for i in range(100):
  try:pages=json.load(urllib.request.urlopen(f'http://127.0.0.1:{debug_port}/json'));break
  except Exception:time.sleep(.1)
 else:raise RuntimeError('Chromium did not start')
 ws=websocket.create_connection(pages[0]['webSocketDebuggerUrl'],timeout=10);seq=[0]
 def cmd(method,params={}):
  seq[0]+=1;ident=seq[0];ws.send(json.dumps({'id':ident,'method':method,'params':params}))
  while True:
   msg=json.loads(ws.recv())
   if msg.get('id')==ident:
    if 'error' in msg:raise RuntimeError(msg)
    return msg.get('result',{})
 def ev(expr):
  r=cmd('Runtime.evaluate',{'expression':expr,'returnByValue':True,'awaitPromise':True});
  if 'exceptionDetails' in r:raise RuntimeError(r)
  return r['result'].get('value')
 cmd('Page.enable');cmd('Runtime.enable');cmd('Emulation.setDeviceMetricsOverride',{'width':1000,'height':700,'deviceScaleFactor':1,'mobile':False})
 mock='''window._animCalls=0;const originalAnimate=Element.prototype.animate;Element.prototype.animate=function(...a){window._animCalls++;return originalAnimate.apply(this,a)};window._calls=[];window._store={firstRunComplete:true,settings:{autoPip:false,bookmarksBar:true},bookmarks:[{title:"Saved",url:"https://example.com/"}],session:{active:2,tabs:[{id:1,url:null,title:"One"},{id:2,url:null,title:"Two"},{id:3,url:null,title:"Three"},{id:4,url:null,title:"Four"}]}};window.__TAURI_INTERNALS__={invoke:(name,args)=>{window._calls.push({name,args});return Promise.resolve()}};window.__TAURI__={window:{getCurrentWindow:()=>({isMaximized:async()=>false,minimize:async()=>{},toggleMaximize:async()=>{},close:async()=>{}})},event:{listen:async()=>()=>{}},core:{invoke:async(name,args={})=>{window._calls.push({name,args});if(name==='get_setting')return window._store[args.key]??null;if(name==='set_setting'){window._store[args.key]=structuredClone(args.value);return;}if(name==='video_pip')return 'none';return null}}};'''
 drag=next(pathlib.Path.home().glob('.cargo/registry/src/*/tauri-2.12.5/src/window/scripts/drag.js')).read_text().replace('__TEMPLATE_os_name__',json.dumps('windows'))
 cmd('Page.addScriptToEvaluateOnNewDocument',{'source':mock+'\n'+drag});cmd('Page.navigate',{'url':f'http://127.0.0.1:{server.server_address[1]}/index.html'})
 for _ in range(100):
  if ev('document.querySelectorAll(".tab").length===4'):break
  time.sleep(.1)
 else:raise RuntimeError('tabs did not initialize')
 assert ev('document.querySelector("#bookmarks-bar")===null')
 # The download icon (including its progress ring) must not disappear at compact widths.
 assert ev('getComputedStyle(document.querySelector(".download-icon")).display')!='none'
 assert ev('_store.bookmarks.length')==1
 assert ev('(()=>{let h=document.querySelector(".chrome").getBoundingClientRect();let v=document.querySelector("#viewport").getBoundingClientRect();return Math.abs(v.top-h.bottom)<1})()')
 assert ev('[...document.querySelectorAll("#tabs .tab,#tabs .tab-name,#tabs .tab-close")].every(n=>getComputedStyle(n).cursor==="default")')
 def order():return ev('[...document.querySelectorAll("#tabs .tab")].map(t=>Number(t.dataset.tabId))')
 def rect(id):return ev('(()=>{let r=document.querySelector(\'.tab[data-tab-id="'+str(id)+'"] .tab-name\').getBoundingClientRect();return {x:r.left+r.width/2,y:r.top+r.height/2}})()')
 def mouse(typ,x,y,button='none',buttons=0):cmd('Input.dispatchMouseEvent',{'type':typ,'x':x,'y':y,'button':button,'buttons':buttons,'clickCount':1})
 p=rect(1);q=rect(4);mouse('mouseMoved',p['x'],p['y']);mouse('mousePressed',p['x'],p['y'],'left',1)
 for i in range(1,12):mouse('mouseMoved',p['x']+(q['x']+35-p['x'])*i/11,p['y'],'none',1)
 assert ev('getComputedStyle(document.querySelector("#tabs .tab-name")).cursor==="default"');assert ev('!!document.querySelector(".tab-drag-ghost .tab-name")');assert order()==[2,3,4,1],order();assert ev('_store.session.tabs.map(t=>t.id)')==[1,2,3,4];assert ev('_animCalls')>0
 ghost=ev('(()=>{let g=document.querySelector(".tab-drag-ghost").getBoundingClientRect();return {left:g.left,width:g.width}})()'); assert ghost['left']<q['x']+35<ghost['left']+ghost['width'],ghost
 mouse('mouseReleased',q['x']+35,p['y'],'left',0);time.sleep(.15)
 assert order()==[2,3,4,1],order();assert ev('document.querySelector(".tab.active").dataset.tabId')=='2';assert ev('_store.session.tabs.map(t=>t.id)')==[2,3,4,1];assert not ev('_calls.some(c=>c.name==="plugin:window|start_dragging")')
 # After a drag the next genuine click must work.
 p=rect(1);mouse('mouseMoved',p['x'],p['y']);mouse('mousePressed',p['x'],p['y'],'left',1);mouse('mouseReleased',p['x'],p['y'],'left',0);time.sleep(.15);assert ev('document.querySelector(".tab.active").dataset.tabId')=='1'
 # Dropping far away cancels the reorder.
 p=rect(1);mouse('mousePressed',p['x'],p['y'],'left',1);mouse('mouseMoved',p['x']-100,p['y'],'none',1);mouse('mouseMoved',p['x']-100,p['y']+100,'none',1)
 assert ev('(()=>{let a=document.querySelector("#tabs-track").getBoundingClientRect(),g=document.querySelector(".tab-drag-ghost").getBoundingClientRect();return g.top>=a.top-.1&&g.bottom<=a.bottom+.1&&g.left>=a.left-.1&&g.right<=a.right+.1})()')
 assert ev('document.querySelector(".tab-drag-ghost").classList.contains("invalid")')
 mouse('mouseReleased',p['x']-100,p['y']+100,'left',0);time.sleep(.15);assert order()==[2,3,4,1]
 # Releasing just a pixel below the strip cancels rather than committing.
 p=rect(1);edge=ev('document.querySelector("#tabs-track").getBoundingClientRect().bottom');mouse('mousePressed',p['x'],p['y'],'left',1);mouse('mouseMoved',p['x']-150,p['y'],'none',1);mouse('mouseMoved',p['x']-150,edge+1,'none',1);mouse('mouseReleased',p['x']-150,edge+1,'left',0);time.sleep(.15);assert order()==[2,3,4,1]
 # Empty space on the tab strip still belongs to the window drag region.
 trackrect=ev('(()=>{let r=document.querySelector("#tabs-track").getBoundingClientRect();return {x:r.right-8,y:r.top+r.height/2}})()');mouse('mouseMoved',trackrect['x'],trackrect['y']);mouse('mousePressed',trackrect['x'],trackrect['y'],'left',1);mouse('mouseReleased',trackrect['x'],trackrect['y'],'left',0);assert ev('_calls.some(c=>c.name==="plugin:window|start_dragging")')
 # Overflow case: add enough tabs and drag the last one across the strip by
 # hovering at the left edge, allowing actual Chromium scrollLeft to change.
 for _ in range(9):ev('document.querySelector("#add-tab").click()');time.sleep(.04)
 time.sleep(.2);initial=ev('document.querySelector("#tabs-track").scrollLeft');assert initial>0,initial
 last=order()[-1];p=rect(last);tr=ev('(()=>{let r=document.querySelector("#tabs-track").getBoundingClientRect();return {left:r.left,right:r.right,y:r.top+r.height/2}})()')
 mouse('mouseMoved',p['x'],p['y']);mouse('mousePressed',p['x'],p['y'],'left',1);mouse('mouseMoved',tr['left']+7,p['y'],'none',1);time.sleep(1.4)
 assert ev('document.querySelector("#tabs-track").scrollLeft')<initial
 mouse('mouseReleased',tr['left']+7,p['y'],'left',0);time.sleep(.15);assert order()[0]==last,order()
 print('Chromium mouse test passed: strict tab-bar bounds, normal cursor, saved bookmarks, live drag, cancellation, scroll and window drag')
finally:
 proc.terminate()
 try:proc.wait(timeout=5)
 except subprocess.TimeoutExpired:proc.kill();proc.wait()
 server.shutdown();server.server_close();shutil.rmtree(profile,ignore_errors=True)
