import test from 'node:test';
import assert from 'node:assert/strict';
import {b64,unb64,newIdentity,seal,open,sessionId,publicKey,fingerprint} from '../src/protocol.mjs';
import {signedReceiver,inspectChallenge,protectInvitation} from '../src/signed-challenge.mjs';
const sdp='v=0\r\na=fingerprint:sha-256 '+ 'AA:'.repeat(31)+'AA'+'\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n';
test('signed challenge rejects active substitution before encryption',async()=>{
 const now=Date.now(),alice=await newIdentity(),bob=await newIdentity(),mallory=await newIdentity();
 const b=await signedReceiver(bob,now),m=await signedReceiver(mallory,now);
 const expected=await fingerprint(await publicKey(bob)),code=await seal(alice,'offer',sessionId(),'text',sdp,now);
 assert.equal((await inspectChallenge(b.challenge,now)).fingerprint,expected);
 await assert.rejects(protectInvitation(m.challenge,code,expected,now));
 await assert.rejects(protectInvitation(b.challenge,code,'',now));
 const obj=JSON.parse(new TextDecoder().decode(unb64(b.challenge.slice(6))));
 obj.p[1]=(await inspectChallenge(m.challenge,now)).raw;
 const tampered='OMSC2.'+b64(new TextEncoder().encode(JSON.stringify(obj)));
 await assert.rejects(inspectChallenge(tampered,now));
 const p=await protectInvitation(b.challenge,code,expected,now);
 assert.equal(await b.receive(p.visual,p.audio,now),code);
 await assert.rejects(b.receive(p.visual,p.audio,now));m.close();
});
test('signed challenge expiry and simultaneous single-use decode',async()=>{
 const now=Date.now(),id=await newIdentity(),r=await signedReceiver(id,now),fp=await fingerprint(await publicKey(id)),code=await seal(await newIdentity(),'offer',sessionId(),'text',sdp,now);
 await assert.rejects(inspectChallenge(r.challenge,now+120000));
 const p=await protectInvitation(r.challenge,code,fp,now);
 const results=await Promise.allSettled([r.receive(p.visual,p.audio,now),r.receive(p.visual,p.audio,now)]);
 assert.equal(results.filter(x=>x.status==='fulfilled').length,1);
 const r2=await signedReceiver(id,now),p2=await protectInvitation(r2.challenge,code,fp,now);
 const pending=r2.receive(p2.visual,p2.audio,now);r2.close();await assert.rejects(pending);
});

test('answer binds exact signed offer and intended recipient, legacy downgrade rejected',async()=>{
 const {sealBoundAnswer,requireBoundAnswer}=await import('../src/protocol.mjs');
 const now=Date.now(),a=await newIdentity(),b=await newIdentity(),id=sessionId();
 const offer=await open(await seal(a,'offer',id,'text',sdp,now),now);
 const other=await open(await seal(a,'offer',id,'text',sdp,now+1),now+1);
 const answer=await open(await sealBoundAnswer(b,offer,sdp,now),now);
 assert.equal(requireBoundAnswer(answer,offer),answer);
 assert.throws(()=>requireBoundAnswer(answer,other));
 const otherKey=await publicKey(b);assert.throws(()=>requireBoundAnswer(answer,{...offer,key:otherKey}));
 assert.throws(()=>requireBoundAnswer({...answer,binding:null},offer));
 await assert.rejects(seal(b,'answer',id,'text',sdp,now));
 await assert.rejects(sealBoundAnswer(b,offer,sdp,offer.expires));
});

test('visual parser rejects oversize PNG dimensions before decoding',async()=>{
 const {readVisual}=await import('../src/capsule.mjs');const h=new Uint8Array(33),v=new DataView(h.buffer);
 h.set([137,80,78,71,13,10,26,10]);v.setUint32(8,13);h.set(new TextEncoder().encode('IHDR'),12);v.setUint32(16,100000);v.setUint32(20,100000);
 await assert.rejects(readVisual(new Blob([h])),/PNG dimensions/);
});
