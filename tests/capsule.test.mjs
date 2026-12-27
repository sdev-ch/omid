import test from 'node:test';
import assert from 'node:assert/strict';
import {pack,unpack,visualCells,readVisualCells,sound,readSound,AUDIO_MAX} from '../src/capsule.mjs';
import {frames,Assembly,CHUNK,MAX_FRAMES} from '../src/qr-transport.mjs';
import {seal,open,newIdentity,sessionId} from '../src/protocol.mjs';
const code='OMP1.'+'aBc123_-'.repeat(400);
test('capsule lossless across visual cells and audible WAV bytes',async()=>{
 const p=await pack(code);assert.equal(await unpack(readVisualCells(visualCells(p))),code);
 const wav=sound(p);assert.equal(await unpack(readSound(wav)),code);
 const cell=visualCells(p);cell[0]=255;assert.throws(()=>readVisualCells(cell));
 const bad=p.slice();bad[17]^=1;await assert.rejects(unpack(bad));
 const silence=wav.slice();silence.fill(0,44,284);assert.throws(()=>readSound(silence));
 assert.throws(()=>readSound(wav.subarray(0,wav.length-2)));
});
test('compressed capsule cannot expand past declared limit',async()=>{
 const p=await pack(code);assert.equal(p[8],1);
 new DataView(p.buffer).setUint32(13,10);await assert.rejects(unpack(p));
});
test('QR out of order, identical duplicates and mixed fragments',async()=>{
 const p=await frames(code),a=new Assembly();await a.add(p[2]);await a.add(p[2]);
 const other=await frames(code+'b');await assert.rejects(a.add(other[1]));
 let r;for(const q of p.filter((_,i)=>i!==2).reverse())r=await a.add(q);
 assert.equal(r.code,code);
 await assert.rejects(frames('OMP1.'+'a'.repeat(CHUNK*MAX_FRAMES)));
});
test('QR expiry and corrupt assembly rejected',async()=>{
 const p=await frames(code),a=new Assembly();await a.add(p[0],1);assert.equal((await a.add(p[1],600002)).count,1);
 a.reset();await a.add(p[0].slice(0,-1)+'Z');for(const q of p.slice(1,-1))await a.add(q);await assert.rejects(a.add(p.at(-1)));
});
test('all carrier forms retain original signed invitation and expiry',async()=>{
 const fp='AA:'.repeat(31)+'AA';
 const sdp='v=0\r\na=fingerprint:sha-256 '+fp+'\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n';
 const id=await newIdentity(),issued=Date.now(),original=await seal(id,'offer',sessionId(),'text',sdp,issued);
 const packet=await pack(original);assert.ok(packet.length<=AUDIO_MAX);
 for(const restored of [await unpack(readVisualCells(visualCells(packet))),await unpack(readSound(sound(packet)))]){
  assert.equal(restored,original);assert.equal((await open(restored,issued)).kind,'offer');await assert.rejects(open(restored,issued+600001));
 }
});
