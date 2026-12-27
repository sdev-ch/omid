import test from 'node:test';
import assert from 'node:assert/strict';
import {newIdentity,publicKey,fingerprint,sessionId,seal,open,b64,unb64,validatePacket,validateSdp,allowedCandidatePair,MAX_BUFFERED_BYTES,TTL} from '../src/protocol.mjs';
import {catalogs,locale} from '../src/locales.mjs';
import {readFileSync} from 'node:fs';
const sdp='v=0\r\na=fingerprint:sha-256 '+Array(32).fill('AA').join(':')+'\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=candidate:1 1 UDP 1 127.0.0.1 9999 typ host\r\n';
const now=1700000000000;
const identity=await newIdentity();
test('identity is non-extractable and fingerprint is stable',async()=>{assert.equal(identity.privateKey.extractable,false);await assert.rejects(crypto.subtle.exportKey('pkcs8',identity.privateKey));const key=await publicKey(identity);assert.equal(await fingerprint(key),await fingerprint(key));assert.match(await fingerprint(key),/^(?:[A-F0-9]{4} ){15}[A-F0-9]{4}$/);});
test('signed invitation round trip',async()=>{const id=sessionId();const code=await seal(identity,'offer',id,'text',sdp,now);const e=await open(code,now);assert.equal(e.session,id);assert.equal(e.sdp,sdp);assert.equal(e.key,await publicKey(identity));});
test('tampering rejected',async()=>{const code=await seal(identity,'offer',sessionId(),'text',sdp,now);const v=JSON.parse(new TextDecoder().decode(unb64(code.slice(5))));v.p[5]='video';const tampered='OMP1.'+b64(new TextEncoder().encode(JSON.stringify(v)));await assert.rejects(open(tampered,now));});
test('expiry, future issue, malformed and oversized invitations rejected',async()=>{const code=await seal(identity,'offer',sessionId(),'text',sdp,now);await assert.rejects(open(code,now+TTL+1));await assert.rejects(open(code,now-60001));await assert.rejects(open('bad',now));await assert.rejects(open('OMP1.'+'A'.repeat(262144),now));});
test('relay and srflx SDP rejected',()=>{assert.throws(()=>validateSdp(sdp.replace('typ host','typ relay')));assert.throws(()=>validateSdp(sdp.replace('typ host','typ srflx')));});
test('bounded packets, invalid JSON and unexpected keys',()=>{const id=crypto.randomUUID();assert.deepEqual(validatePacket(JSON.stringify({t:'text',id,body:'hello'})),{t:'text',id,body:'hello'});assert.deepEqual(validatePacket(JSON.stringify({t:'ack',id})),{t:'ack',id});assert.throws(()=>validatePacket(JSON.stringify({t:'text',id,body:'x'.repeat(4001)})));assert.throws(()=>validatePacket(JSON.stringify({t:'ack',id,extra:true})));assert.throws(()=>validatePacket('bad'));});
test('localization parity, HTML coverage and fallback',()=>{const keys=Object.keys(catalogs.en).sort();for(const c of Object.values(catalogs))assert.deepEqual(Object.keys(c).sort(),keys);const html=readFileSync(new URL('../index.html',import.meta.url),'utf8');for(const match of html.matchAll(/data-(?:i|placeholder)="([^"]+)"/g))assert.ok(keys.includes(match[1]),match[1]);assert.equal(locale('bogus'),'en');});

test('reject misleading candidate type, invalid fingerprint, weak media and mode mismatch',()=>{
 assert.throws(()=>validateSdp(sdp.replace('typ host','typ relay x host typ host'),'text'));
 assert.throws(()=>validateSdp(sdp.replace('typ host','typ host typ relay'),'text'));
 assert.throws(()=>validateSdp(sdp.replace('AA:AA','AA'),'text'));
 assert.throws(()=>validateSdp(sdp.replace('UDP/DTLS/SCTP','UDP/SCTP'),'text'));
 assert.throws(()=>validateSdp(sdp+'m=video 9 UDP/TLS/RTP/SAVPF 96\r\n','text'));
 assert.throws(()=>validateSdp(sdp+'a=crypto:1 bogus\r\n','text'));
 assert.throws(()=>validateSdp(sdp.replace('9999','99999'),'text'));
 assert.equal(validateSdp(sdp,'text'),sdp);
});
test('selected path policy fails closed for unknown and relay types',()=>{
 for(const l of ['host','prflx'])for(const r of ['host','prflx'])assert.equal(allowedCandidatePair(l,r),true);
 for(const t of ['relay','srflx',undefined,'unknown']){assert.equal(allowedCandidatePair(t,'host'),false);assert.equal(allowedCandidatePair('host',t),false);}
 assert.equal(MAX_BUFFERED_BYTES,262144);
});
