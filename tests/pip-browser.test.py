"""Chromium pointer/slider smoke test; native WebView2 and window reparenting are not covered."""
import json, pathlib, shutil, socket, subprocess, tempfile, time, urllib.request
import websocket
root=pathlib.Path(__file__).resolve().parents[1]
sock=socket.socket();sock.bind(('127.0.0.1',0));port=sock.getsockname()[1];sock.close()
profile=tempfile.mkdtemp(prefix='questnet-pip-chromium-')
proc=subprocess.Popen(['chromium','--headless=new','--no-sandbox','--disable-gpu','--disable-dev-shm-usage','--remote-debugging-port='+str(port),'--remote-allow-origins=*','--user-data-dir='+profile,'about:blank'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
try:
 for _ in range(100):
  try: pages=json.load(urllib.request.urlopen(f'http://127.0.0.1:{port}/json'));break
  except Exception: time.sleep(.1)
 else: raise RuntimeError('Chromium did not start')
 ws=websocket.create_connection(pages[0]['webSocketDebuggerUrl'],timeout=10);seq=0
 def cmd(method,params={}):
  global seq
  seq+=1;ws.send(json.dumps({'id':seq,'method':method,'params':params}))
  while True:
   msg=json.loads(ws.recv())
   if msg.get('id')==seq:
    if 'error' in msg: raise RuntimeError(msg)
    return msg.get('result',{})
 def ev(expression):
  r=cmd('Runtime.evaluate',{'expression':expression,'returnByValue':True,'awaitPromise':True})
  if 'exceptionDetails' in r: raise RuntimeError(r)
  return r['result'].get('value')
 def mouse(kind,x,y,button='none',buttons=0):cmd('Input.dispatchMouseEvent',{'type':kind,'x':x,'y':y,'button':button,'buttons':buttons,'clickCount':1})
 cmd('Runtime.enable');cmd('Emulation.setDeviceMetricsOverride',{'width':480,'height':300,'deviceScaleFactor':1,'mobile':False})
 ev('''document.body.innerHTML='<video style="width:480px;height:300px"></video>'; window.video=document.querySelector('video');let paused=false;Object.defineProperties(video,{paused:{get:()=>paused},ended:{value:false},readyState:{value:4},videoWidth:{value:480},videoHeight:{value:300},duration:{value:120}}); video.getBoundingClientRect=()=>({width:480,height:300});window.messages=[];window.chrome={webview:{postMessage:x=>messages.push(x)}};let a=Element.prototype.attachShadow;Element.prototype.attachShadow=function(o){window.shadow=a.call(this,o);return shadow};''')
 assert ev((root/'src/pip-request.js').read_text())=='started'
 assert ev('shadow.querySelector("button[aria-label=\\"Выключить звук\\"]").getBoundingClientRect().width')>0
 # First move reveals the controls. The second reaches the button.
 mouse('mouseMoved',150,150);time.sleep(.22)
 pos=ev('''(()=>{let r=shadow.querySelector('button[aria-label="Выключить звук"]').getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()''')
 mouse('mouseMoved',pos['x'],pos['y']);time.sleep(.25)
 assert ev('getComputedStyle(shadow.querySelector(\'input[aria-label="Громкость видео"]\').parentElement).opacity')=='1'
 r=ev('''(()=>{let r=shadow.querySelector('input[aria-label="Громкость видео"]').getBoundingClientRect();return {x:r.x+r.width/2,top:r.top,bottom:r.bottom}})()''')
 assert r['bottom']-r['top']>60
 mouse('mouseMoved',r['x'],r['top']+14);time.sleep(.05)
 assert ev('getComputedStyle(shadow.querySelector(\'input[aria-label="Громкость видео"]\').parentElement).opacity')=='1'
 mouse('mousePressed',r['x'],r['top']+14,'left',1);mouse('mouseReleased',r['x'],r['top']+14,'left',0)
 high=ev('video.volume');assert high>.65,high
 mouse('mouseMoved',r['x'],r['bottom']-14);mouse('mousePressed',r['x'],r['bottom']-14,'left',1);mouse('mouseReleased',r['x'],r['bottom']-14,'left',0)
 low=ev('video.volume');assert low<.35,low
 assert not ev('messages.includes("questnet-mini:drag")')
 mouse('mouseMoved',400,100);time.sleep(.25)
 assert ev('getComputedStyle(shadow.querySelector(\'input[aria-label="Громкость видео"]\').parentElement).opacity')=='0'
 print('Chromium mini-player: hover transition, vertical volume and pointer interaction passed (native WebView2 not tested)')
finally:
 proc.terminate()
 try:proc.wait(timeout=5)
 except subprocess.TimeoutExpired:proc.kill();proc.wait()
 shutil.rmtree(profile,ignore_errors=True)
