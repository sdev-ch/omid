// Run with: npm install --no-save --ignore-scripts playwright@1.56.1
// npx playwright install chromium; python3 -m http.server 8000 --bind 127.0.0.1
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const browser=await chromium.launch({headless:true,args:['--use-fake-device-for-media-stream','--use-fake-ui-for-media-stream']});
const url=process.env.OMID_URL||'http://localhost:8000/';
try{
 const c1=await browser.newContext(),c2=await browser.newContext();
 const a=await c1.newPage(),b=await c2.newPage(),errors=[];
 for(const p of [a,b])p.on('pageerror',e=>errors.push(e.message));
 await Promise.all([a.goto(url),b.goto(url)]);
 for(const p of [a,b])await p.waitForFunction(()=>document.getElementById('identity').textContent.length>10);
 const id1=await a.locator('#identity').textContent(),id2=await b.locator('#identity').textContent();assert.notEqual(id1,id2);
 await a.reload();await a.waitForFunction(()=>document.getElementById('identity').textContent.length>10);assert.equal(await a.locator('#identity').textContent(),id1);
 await b.locator('#lang').selectOption('ar');assert.equal(await b.locator('html').getAttribute('dir'),'rtl');await b.locator('#lang').selectOption('fr');
 for(const selected of ['text','audio','video']){
  await a.locator('#mode').selectOption(selected);await a.locator('#offer').click();await a.waitForFunction(()=>document.getElementById('out').value.startsWith('OMP1.'));
  await b.locator('#in').fill(await a.locator('#out').inputValue());await b.locator('#accept').click();await b.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await b.locator('#peerFingerprint').textContent(),id1);assert.equal(await b.locator('#confirm').isDisabled(),true);await b.locator('#verified').check();await b.locator('#confirm').click();await b.waitForFunction(()=>document.getElementById('out').value.startsWith('OMP1.'));
  await a.locator('#in').fill(await b.locator('#out').inputValue());await a.locator('#accept').click();await a.locator('#verifyBox').waitFor({state:'visible'});assert.equal(await a.locator('#peerFingerprint').textContent(),id2);await a.locator('#verified').check();await a.locator('#confirm').click();
  for(const p of [a,b])await p.waitForFunction(()=>!document.getElementById('send').disabled,{},{timeout:25000});
  await a.locator('#message').fill('Ømid <b>plain text</b>');await a.locator('#send').click();await b.locator('.bubble').filter({hasText:'Ømid <b>plain text</b>'}).waitFor();assert.equal(await b.locator('.bubble b').count(),0);
  await a.locator('[data-receipt=received]').waitFor();
  if(selected!=='text'){for(const p of [a,b])await p.waitForFunction(()=>document.getElementById('remoteVideo').srcObject?.getAudioTracks().length>0);}
  await a.locator('#close').click();await b.locator('#close').click();assert.equal(await a.locator('#messages .bubble').count(),0);
  console.log('PASS',selected);
 }
 assert.deepEqual(errors,[]);
 console.log('PASS persistent identity, RTL, signed pairing, receipts, text rendering, media and reset (same host, fake media)');
}finally{await browser.close();}
