import test from 'node:test';
import assert from 'node:assert/strict';
import {newIdentity,seal,open,sessionId,publicKey} from '../src/protocol.mjs';
import {createSplitReceiver,splitInvitation,modulateShare,demodulateShare} from '../src/split.mjs';
import {createPortableIdentity,restorePortableIdentity} from '../src/portable-identity.mjs';
async function invitation(now,identity=undefined){const fp='AA:'.repeat(31)+'AA';return seal(identity||await newIdentity(),'offer',sessionId(),'text','v=0\r\na=fingerprint:sha-256 '+fp+'\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n',now);}
test('two carriers, intended receiver, short audio, no plaintext',async()=>{
 const now=Date.now(),code=await invitation(now),a=await createSplitReceiver(now),b=await createSplitReceiver(now);
 const p=await splitInvitation(a.challenge,code,now);assert.equal(p.audio.length,56);
 await assert.rejects(b.receive(p.visual,p.audio,now));await assert.rejects(a.receive(p.visual,new Uint8Array(0),now));
 assert.equal(Buffer.from(p.visual).includes(Buffer.from(code)),false);
 const signal=modulateShare(p.audio);assert.equal(signal.length/24000,.64);
 for(let i=0;i<signal.length;i++)signal[i]=signal[i]*.35+((i%11)-5)*.001;
 assert.deepEqual(demodulateShare(signal),p.audio);
 assert.equal(await a.receive(p.visual,demodulateShare(signal),now),code);
 await assert.rejects(a.receive(p.visual,p.audio,now));b.close();
});
test('tampering, mixing same recipient transmissions, expiry and cancel',async()=>{
 const now=Date.now(),a=await createSplitReceiver(now),code=await invitation(now),p=await splitInvitation(a.challenge,code,now),q=await splitInvitation(a.challenge,code,now);
 await assert.rejects(a.receive(p.visual,q.audio,now));const bad=p.visual.slice();bad[bad.length-1]^=1;await assert.rejects(a.receive(bad,p.audio,now));
 assert.equal(await a.receive(p.visual,p.audio,now),code);
 const b=await createSplitReceiver(now);await assert.rejects(splitInvitation(b.challenge,code,now+120000));
 b.close();await assert.rejects(b.receive(p.visual,p.audio,now));
 const s=modulateShare(p.audio);assert.throws(()=>demodulateShare(s.subarray(0,s.length-1)));s.fill(0,0,120);assert.throws(()=>demodulateShare(s));
});
test('portable identity restored without original device, same signing identity',async()=>{
 const p=await createPortableIdentity(),restored=await restorePortableIdentity(p.backup,p.recoveryCode),now=Date.now();
 assert.equal(await publicKey(restored),p.publicKey);assert.equal(restored.privateKey.extractable,false);
 assert.equal((await open(await invitation(now,restored),now)).key,p.publicKey);
 await assert.rejects(crypto.subtle.exportKey('pkcs8',restored.privateKey));
 const wrong=await createPortableIdentity();await assert.rejects(restorePortableIdentity(p.backup,wrong.recoveryCode));
 const bad=p.backup.slice();bad[bad.length-1]^=1;await assert.rejects(restorePortableIdentity(bad,p.recoveryCode));
});
