// Run with: npm install --no-save --ignore-scripts playwright@1.56.1
// npx playwright install chromium; python3 -m http.server 8000 --bind 127.0.0.1
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const browser=await chromium.launch({headless:true,args:['--use-fake-device-for-media-stream','--use-fake-ui-for-media-stream']});
const url=process.env.OMID_URL||'http://localhost:8000/';
try{
 const c1=await browser.newContext({viewport:{width:390,height:844},permissions:['clipboard-read','clipboard-write']}),c2=await browser.newContext({viewport:{width:390,height:844},permissions:['clipboard-read','clipboard-write']});
 const a=await c1.newPage(),b=await c2.newPage(),errors=[],external=[];let usedOffer='';
 for(const ctx of [c1,c2])await ctx.route('**/*',async route=>{if(new URL(route.request().url()).origin!==new URL(url).origin){external.push(route.request().url());await route.abort();}else await route.continue();});
 for(const p of [a,b])p.on('pageerror',e=>errors.push(e.message));
 await Promise.all([a.goto(url),b.goto(url)]);
 for(const p of [a,b])await p.waitForFunction(()=>document.getElementById('identity').textContent.length>10);
 const id1=await a.locator('#identity').textContent(),id2=await b.locator('#identity').textContent();assert.notEqual(id1,id2);
 for(const p of [a,b]){assert.equal(await p.locator('#home').isVisible(),true);assert.equal(await p.locator('#pairPane').isVisible(),false);assert.equal(await p.locator('#settingsPane').isVisible(),false);assert.equal(await p.locator('#chatPane').isVisible(),false);}
 await a.locator('#startNew').click();
 // Cancel while permission acquisition is outstanding; late tracks must stop.
 await a.evaluate(()=>{const original=navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);navigator.mediaDevices.getUserMedia=constraints=>new Promise(resolve=>{window.releaseTestMedia=async()=>{const s=await original(constraints);window.testLateTracks=s.getTracks();resolve(s);navigator.mediaDevices.getUserMedia=original;};});});
 await a.locator('#mode').selectOption('audio');await a.locator('#offer').click();await a.waitForFunction(()=>!!window.releaseTestMedia);await a.locator('#close').click();await a.evaluate(()=>window.releaseTestMedia());await a.waitForFunction(()=>window.testLateTracks?.every(t=>t.readyState==='ended')&&!document.getElementById('offer').disabled);assert.equal(await a.locator('#out').inputValue(),'');console.log('PASS cancelled permission acquisition releases late tracks');
 await a.reload();await a.waitForFunction(()=>document.getElementById('identity').textContent.length>10);assert.equal(await a.locator('#identity').textContent(),id1);
 await b.locator('#settingsToggle').click();
 for(const lang of ['ar','en','fr','ar','fr']){
  await b.locator('#lang').selectOption(lang);
  assert.equal(await b.locator('html').getAttribute('dir'),lang==='ar'?'rtl':'ltr');
  const bad=await b.evaluate(lang=>[...document.querySelectorAll('[data-i],#splitStatus,#nextAction,#status')].filter(e=>{const s=e.textContent;return lang==='ar'?!/[\u0600-\u06ff]/.test(s):/[\u0600-\u06ff]/.test(s);}).map(e=>e.id||e.dataset.i),lang);
  assert.deepEqual(bad,[]);
 }
 await b.evaluate(()=>document.documentElement.dataset.theme='light');assert.equal(await b.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--accent').trim().toUpperCase()),'#2548D8');
 await b.locator('#theme').click();assert.equal(await b.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--accent').trim().toUpperCase()),'#91ACFF');
 console.log('PASS language isolation, live Split status translation and blue themes');await b.locator('#settingsClose').click();
 // Ordinary user journey: copy the invitation link, open it on B, send back
 // the reply using the clipboard, compare the actual displayed identity, chat.
 await a.locator('#startNew').click();await a.locator('#offer').click();
 await a.locator('#copy').waitFor({state:'visible'});await a.locator('#copy').click();
 const invitation=await a.evaluate(()=>navigator.clipboard.readText());
 assert.match(invitation,/^https:\/\/sdev-ch\.github\.io\/omid\/#invite=OMP1\./);
 await b.goto(url+new URL(invitation).hash);
 await b.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await b.evaluate(()=>location.hash),'');
 assert.equal(await b.locator('#peerFingerprint').textContent(),id1);await b.locator('#verified').check();await b.locator('#confirm').click();
 await b.locator('#copy').waitFor({state:'visible'});await b.locator('#copy').click();
 const reply=await b.evaluate(()=>navigator.clipboard.readText());assert.match(reply,/^OMP1\./);
 await a.evaluate(value=>navigator.clipboard.writeText(value),reply);await a.locator('#pasteCode').click();
 await a.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await a.locator('#peerFingerprint').textContent(),id2);await a.locator('#verified').check();await a.locator('#confirm').click();
 for(const p of [a,b]){await p.locator('#chatPane').waitFor({state:'visible'});assert.equal(await p.locator('#settingsPane').isVisible(),false);assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);}
 await a.locator('#message').fill('Bonjour !');await a.locator('#send').click();await b.locator('.bubble').filter({hasText:'Bonjour !'}).waitFor();
 await b.locator('#message').fill('Salut !');await b.locator('#send').click();await a.locator('.bubble').filter({hasText:'Salut !'}).waitFor();
 await a.locator('#leaveChat').click();await b.locator('#home').waitFor({state:'visible'});
 console.log('PASS mobile consumer flow: private invitation link, clipboard reply and two-way chat without advanced settings');
 for(const selected of ['text','audio','video']){
  await a.locator('#startNew').click();await b.locator('#startJoin').click();await a.locator('#mode').selectOption(selected);await a.locator('#offer').click();await a.waitForFunction(()=>document.getElementById('out').value.startsWith('OMP1.'));
  if(selected!=='text')assert.equal(await a.evaluate(()=>document.getElementById('localVideo').srcObject.getTracks().every(t=>!t.enabled)),true);
  usedOffer=await a.locator('#out').inputValue();
  if(selected==='text'){
   for(const p of [a,b]){await p.locator('#settingsToggle').click();await p.locator('#advanced > summary').click();await p.locator('#splitLab summary').click();}
   await b.locator('#splitNew').click();await b.waitForFunction(()=>document.getElementById('splitChallengeOut').value.startsWith('OMSC2.'));
   await a.locator('#splitChallengeIn').fill(await b.locator('#splitChallengeOut').inputValue());await a.locator('#splitInspect').click();await a.waitForFunction(()=>document.getElementById('splitRecipient').textContent.length>10);
   await a.locator('#splitExpected').fill(id2);await a.locator('#splitMake').click();await a.waitForFunction(()=>document.getElementById('splitSoundOut').value.length===75);
   await b.locator('#splitVisualIn').fill(await a.locator('#splitVisualOut').inputValue());await b.locator('#splitSoundIn').fill(await a.locator('#splitSoundOut').inputValue());await b.locator('#splitRead').click();await b.waitForFunction(()=>document.getElementById('in').value.startsWith('OMP1.'));
   await a.locator('#settingsClose').click();assert.equal(await b.locator('#in').inputValue(),usedOffer);assert.equal(await b.locator('#verifyBox').isVisible(),false);
   console.log('PASS signed Split invitation through actual UI without auto-connect');
  }else{await b.locator('#manualPaste summary').click();await b.locator('#in').fill(usedOffer);}await b.locator('#accept').click();await b.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await b.locator('#peerFingerprint').textContent(),id1);assert.equal(await b.locator('#verifyMode').textContent(),{text:'Texte',audio:'Audio',video:'Vidéo'}[selected]);assert.equal(await b.locator('#confirm').isDisabled(),true);await b.locator('#verified').check();await b.locator('#confirm').click();await b.waitForFunction(()=>document.getElementById('out').value.startsWith('OMP1.'));
  await a.locator('#manualPaste summary').click();await a.locator('#in').fill(await b.locator('#out').inputValue());await a.locator('#accept').click();await a.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await a.locator('#peerFingerprint').textContent(),id2);await a.locator('#verified').check();await a.locator('#confirm').click();
  for(const p of [a,b]){await p.waitForFunction(()=>!document.getElementById('send').disabled,{},{timeout:25000});assert.match(await p.locator('#pairType').textContent(),/^(host|prflx) \/ (host|prflx)$/);}
  await a.locator('#message').fill('Ømid <b>plain text</b>');await a.locator('#send').click();await b.locator('.bubble').filter({hasText:'Ømid <b>plain text</b>'}).waitFor();assert.equal(await b.locator('.bubble b').count(),0);
  await a.locator('[data-receipt=received]').waitFor();await a.locator('#settingsToggle').click();if(!await a.locator('#advanced').evaluate(e=>e.open))await a.locator('#advanced > summary').click();await a.locator('#diagnose').click();const diag=JSON.parse(await a.locator('#diagnostic').inputValue());assert.equal(diag.phase,'connected');assert.equal(diag.configuredIceServers,0);assert.equal(diag.configuredApplicationRelays,0);assert.match(diag.observedCandidateTypes,/^(host|prflx) \/ (host|prflx)$/);assert.equal(Object.keys(diag).length,10);await a.locator('#settingsClose').click();
  if(selected!=='text'){for(const p of [a,b]){await p.waitForFunction(()=>document.getElementById('remoteVideo').srcObject?.getAudioTracks().length>0);assert.equal(await p.evaluate(()=>document.getElementById('localVideo').srcObject.getTracks().every(t=>t.enabled)),true);}await a.locator('#mic').click();assert.equal(await a.evaluate(()=>document.getElementById('localVideo').srcObject.getAudioTracks().every(t=>!t.enabled)),true);}
  const tracks=await a.evaluateHandle(()=>document.getElementById('localVideo').srcObject?.getTracks()||[]);await a.locator('#leaveChat').click();if(await b.locator('#leaveChat').isVisible())await b.locator('#leaveChat').click();await b.locator('#home').waitFor({state:'visible'});assert.equal(await a.locator('#messages .bubble').count(),0);assert.equal(await tracks.evaluate(ts=>ts.every(t=>t.readyState==='ended')),true);await tracks.dispose();
  console.log('PASS',selected);
 }
 await b.reload();await b.waitForFunction(()=>document.getElementById('identity').textContent.length>10);
 await b.locator('#startJoin').click();await b.locator('#manualPaste summary').click();await b.locator('#in').fill(usedOffer);await b.locator('#accept').click();await b.locator('#verifyBox').waitFor({state:'visible'});await b.locator('#verified').check();await b.locator('#confirm').click();
 await b.waitForFunction(()=>document.getElementById('status').dataset.state==='error');
 assert.match(await b.locator('#status').textContent(),/déjà utilisée/);
 assert.equal(await b.locator('#out').inputValue(),'');
 assert.equal(await b.locator('#send').isDisabled(),true);
 assert.deepEqual(external,[]);
 console.log('PASS durable replay refusal, allowed selected path, media release and no external HTTP requests');
 assert.deepEqual(errors,[]);
 console.log('PASS persistent identity, RTL, signed pairing, receipts, text rendering, media and reset (same host, fake media)');
}finally{await browser.close();}
