"""Two real AVDs. Test harness moves invitation bytes; no message relay."""
import json,pathlib,subprocess,time,uuid,sys
D=pathlib.Path("dual-android-evidence");D.mkdir(exist_ok=True)
A,B="emulator-5554","emulator-5556";PKG="ch.sdev.omid"
report={"source":"6aaa2fb4a5d3f78b98e126fe8c9834c32c46e0c0","apk_payload":"published APK, test-only re-signing","stages":[]}
def adb(s,*args,data=None,check=True):
 return subprocess.run(["adb","-s",s,*args],input=data,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=check,timeout=40).stdout
def shell(s,cmd,data=None,check=True):return adb(s,"shell","-T",cmd,data=data,check=check)
def record(label,**kwargs):
 report["stages"].append({"stage":label,**kwargs});(D/"result.json").write_text(json.dumps(report,indent=2));print(label,kwargs,flush=True)
def req(s,op,**kw):
 token=uuid.uuid4().hex
 data=json.dumps({"id":token,"op":op,**kw}).encode()
 shell(s,"run-as "+PKG+" sh -c 'cat > cache/field-command.tmp && mv cache/field-command.tmp cache/field-command.json'",data)
 until=time.monotonic()+20
 while time.monotonic()<until:
  raw=shell(s,"run-as "+PKG+" cat cache/field-response.json",check=False)
  try:r=json.loads(raw)
  except (ValueError,UnicodeError):time.sleep(.1);continue
  if r.get("id")!=token:time.sleep(.1);continue
  if "error" in r:raise RuntimeError(r["error"])
  return r.get("value")
 raise TimeoutError("instrumentation reply "+s)
def js(s,expr):return req(s,"eval",js=expr)
def wait(s,expr,timeout=45):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  if js(s,expr):return
  time.sleep(.25)
 raise AssertionError("UI timeout "+s+" "+str(js(s,"document.getElementById('status')?.textContent")))
def vis(id):return f"!!document.getElementById('{id}')?.getClientRects().length"
def tap(s,id):
 wait(s,vis(id)+"&&!document.getElementById('"+id+"').disabled")
 js(s,f"document.getElementById('{id}').scrollIntoView({{block:'center'}});true")
 time.sleep(.15)
 rect=js(s,f"(()=>{{const r=document.getElementById('{id}').getBoundingClientRect();return {{x:r.x+r.width/2,y:r.y+r.height/2,viewport:innerWidth}};}})()")
 native=req(s,"geometry");scale=native["width"]/rect["viewport"]
 x=round(native["x"]+rect["x"]*scale);y=round(native["y"]+rect["y"]*scale)
 assert native["x"]<=x<native["x"]+native["width"] and native["y"]<=y<native["y"]+native["height"],(id,rect,native)
 shell(s,f"input tap {x} {y}")
 time.sleep(.25)
def value(s,id):return js(s,f"document.getElementById('{id}').value")
def text(s,id):return js(s,f"document.getElementById('{id}').textContent")
def fill(s,id,v):
 wait(s,vis(id));js(s,f"document.getElementById('{id}').value={json.dumps(v)};document.getElementById('{id}').dispatchEvent(new Event('input',{{bubbles:true}}));true")
def snap(s,name):
 time.sleep(.3);raw=adb(s,"exec-out","screencap","-p");assert raw.startswith(b"\x89PNG\r\n\x1a\n");(D/(name+".png")).write_bytes(raw)
def show_code(s):
 js(s,"document.getElementById('showOwnCode').open=true;true")
 return text(s,"ownCodeShare")
def confirm(s,expected):
 wait(s,vis("verifyBox"));assert text(s,"peerFingerprint")==expected
 assert js(s,"document.getElementById('confirm').disabled")
 tap(s,"verified");tap(s,"confirm")
def copy_visible(s):
 tap(s,"copy");time.sleep(.5)
 if js(s,vis("copyFallback")):return value(s,"copyFallback"),"manual copy fallback"
 result=req(s,"clipboard")
 if not result:raise AssertionError("copy produced no accessible content")
 return result,"clipboard"
def paste_visible(s,code):
 req(s,"clipboard",text=code);tap(s,"pasteCode")
 end=time.monotonic()+10
 while time.monotonic()<end:
  if js(s,vis("verifyBox")):return "clipboard"
  if js(s,vis("in")):fill(s,"in",code);tap(s,"accept");return "manual paste fallback"
  time.sleep(.2)
 raise AssertionError("paste did not advance or expose fallback")
procs=[]
try:
 for s in (A,B):
  shell(s,"wm size 480x960");shell(s,"wm density 160");shell(s,"settings put system screen_off_timeout 600000");shell(s,"input keyevent 82");shell(s,"svc wifi enable");shell(s,"svc data disable")
  adb(s,"install","-r","qa-apk/target.apk");adb(s,"install","-r","android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk")
  log=open(D/(s+"-instrumentation.txt"),"wb")
  p=subprocess.Popen(["adb","-s",s,"shell","am","instrument","-w","-e","class","ch.sdev.omid.FieldUiTest","ch.sdev.omid.test/androidx.test.runner.AndroidJUnitRunner"],stdout=log,stderr=subprocess.STDOUT);procs.append((p,log))
 for s in (A,B):
  end=time.monotonic()+60
  while time.monotonic()<end:
   if b"cache" in shell(s,"run-as "+PKG+" ls",check=False):break
   time.sleep(.5)
  wait(s,"document.getElementById('identity')?.textContent.length>10&&!document.getElementById('startNew').disabled",60)
  tap(s,"settingsToggle");js(s,"document.getElementById('lang').value='fr';document.getElementById('lang').dispatchEvent(new Event('change'));true");tap(s,"settingsClose")
  assert js(s,"document.documentElement.lang==='fr'&&document.documentElement.scrollWidth<=innerWidth")
  snap(s,("01A" if s==A else "01B")+"-accueil")
 addresses={s:shell(s,"ip -4 addr show wlan0",check=False).decode() for s in (A,B)}
 (D/"virtual-network.txt").write_text("\n".join(s+"\n"+v for s,v in addresses.items()))
 record("two independent Android apps launched",devices=[A,B])
 ida=text(A,"identity");idb=text(B,"identity");assert ida!=idb
 tap(A,"startNew");tap(A,"offer");wait(A,vis("shareStep"),60);snap(A,"02A-invitation")
 invitation,copy_mode=copy_visible(A);assert invitation.startswith("https://sdev-ch.github.io/omid/#invite=OMP1.")
 record("invitation created",copy=copy_mode);assert show_code(A)==ida
 tap(B,"startJoin");paste_mode=paste_visible(B,invitation);wait(B,vis("verifyBox"));snap(B,"03B-verification")
 confirm(B,ida);wait(B,vis("shareStep"),60);snap(B,"04B-reponse")
 reply,reply_copy=copy_visible(B);assert reply.startswith("OMP1.");assert show_code(B)==idb
 record("recipient verification and reply",paste=paste_mode,copy=reply_copy)
 reply_paste=paste_visible(A,reply);wait(A,vis("verifyBox"));snap(A,"05A-verification");confirm(A,idb)
 for s in (A,B):wait(s,vis("chatPane")+"&&!document.getElementById('send').disabled",60)
 record("direct authenticated session",reply_paste=reply_paste,selected_paths=[text(s,"pairType") for s in (A,B)])
 for s in (A,B):assert text(s,"pairType") in ("host / host","host / prflx","prflx / host","prflx / prflx")
 fill(A,"message","Bonjour depuis le téléphone A !");tap(A,"send")
 wait(B,"document.getElementById('messages').textContent.includes('Bonjour depuis le téléphone A !')")
 fill(B,"message","Salut A, je te reçois !");tap(B,"send")
 wait(A,"document.getElementById('messages').textContent.includes('Salut A, je te reçois !')")
 for s in (A,B):wait(s,"!!document.querySelector('[data-receipt=received]')")
 snap(A,"06A-discussion");snap(B,"06B-discussion");record("two-way chat and receipts",passed=True)
 tap(A,"leaveChat");wait(B,vis("home"));snap(B,"07B-fin");record("disconnect and teardown",passed=True)
 report["result"]="PASS"
except Exception as e:
 report["result"]="FAIL";report["error"]=str(e);print(repr(e),file=sys.stderr)
 for s in (A,B):
  try:snap(s,"failure-"+s)
  except Exception:pass
finally:
 for s in (A,B):
  try:req(s,"finish")
  except Exception:pass
 for p,log in procs:
  try:p.wait(timeout=15)
  except subprocess.TimeoutExpired:p.kill()
  log.close()
 (D/"result.json").write_text(json.dumps(report,indent=2))
if report.get("result")!="PASS":sys.exit(1)
