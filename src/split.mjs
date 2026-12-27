// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
// Recipient-bound two-carrier invitation, independent of media encoding.
import {b64,unb64,open,MAX_CODE} from './protocol.mjs';
import {pack,unpack} from './capsule.mjs';
const enc=new TextEncoder(),TTL=120000,HEADER=101,MAX=MAX_CODE+49+HEADER+16;
const magic=enc.encode('OMSPL001'),audioMagic=enc.encode('OMSA0001');
const random=n=>crypto.getRandomValues(new Uint8Array(n));
const equal=(a,b)=>a.length===b.length&&a.every((x,i)=>x===b[i]);
function join(...p){const out=new Uint8Array(p.reduce((n,b)=>n+b.length,0));let i=0;for(const b of p){out.set(b,i);i+=b.length;}return out;}
const sha=async b=>new Uint8Array(await crypto.subtle.digest('SHA-256',b));
const keys=()=>crypto.subtle.generateKey({name:'ECDH',namedCurve:'P-256'},false,['deriveBits']);
const raw=async k=>new Uint8Array(await crypto.subtle.exportKey('raw',k));
const importPub=b=>crypto.subtle.importKey('raw',b,{name:'ECDH',namedCurve:'P-256'},false,[]);
function challenge(code,now){
 if(!Number.isSafeInteger(now)||now<0||typeof code!=='string'||code.length!==125||!code.startsWith('OMSC1.'))throw Error('challenge format');
 const b=unb64(code.slice(6)),expiry=Number(new DataView(b.buffer).getBigUint64(0));
 if(b.length!==89||b[24]!==4||!Number.isSafeInteger(expiry)||expiry<=now||expiry>now+TTL+10000)throw Error('challenge bounds or expiry');
 return b;
}
async function derive(priv,pub,c,h,secret){
 const shared=new Uint8Array(await crypto.subtle.deriveBits({name:'ECDH',public:await importPub(pub)},priv,256));
 const ikm=join(shared,secret);
 try{
 const hk=await crypto.subtle.importKey('raw',ikm,'HKDF',false,['deriveKey']);
 return await crypto.subtle.deriveKey({name:'HKDF',hash:'SHA-256',salt:await sha(c),info:join(enc.encode('OMID-SPLIT-1'),h)},hk,{name:'AES-GCM',length:256},false,['encrypt','decrypt']);
 }finally{shared.fill(0);ikm.fill(0);}
}
export async function createSplitReceiver(now=Date.now()){
 if(!Number.isSafeInteger(now)||now<0)throw Error('clock');
 const k=await keys(),c=new Uint8Array(89);
 new DataView(c.buffer).setBigUint64(0,BigInt(now+TTL));c.set(random(16),8);c.set(await raw(k.publicKey),24);
 const token='OMSC1.'+b64(c);let priv=k.privateKey,used=false,busy=false,failures=0;
 function close(){priv=null;used=true;}
 return Object.freeze({challenge:token,expires:now+TTL,close,
 async receive(visual,audio,at=Date.now()){
  if(used||busy||!priv)throw Error('receiver unavailable');
  busy=true;const started=performance.now();let a;
  try{
   challenge(token,at);
   if(!(visual instanceof Uint8Array)||visual.length<HEADER+16||visual.length>MAX||!(audio instanceof Uint8Array)||audio.length!==56)throw Error('carrier bounds');
   const v=visual.slice();a=audio.slice();const h=v.subarray(0,HEADER);
   if(!equal(h.subarray(0,8),magic)||!equal(a.subarray(0,8),audioMagic)||!equal(h.subarray(8,24),c.subarray(8,24))||!equal(a.subarray(8,24),c.subarray(8,24)))throw Error('carrier mismatch');
   const secret=a.subarray(24);
   let plain;
   try{
    const key=await derive(priv,h.subarray(24,89),c,h,secret);
    plain=new Uint8Array(await crypto.subtle.decrypt({name:'AES-GCM',iv:h.subarray(89,101),additionalData:join(c,h),tagLength:128},key,v.subarray(HEADER)));
    const code=await unpack(plain);const finishedAt=at+Math.ceil(performance.now()-started);challenge(token,finishedAt);await open(code,finishedAt);
    if(used)throw Error('cancelled');close();return code;
   }finally{secret.fill(0);plain?.fill(0);}
  }catch(e){if(++failures>=4||at>=now+TTL)close();throw e;}
  finally{a?.fill(0);busy=false;}
 }});
}
export async function splitInvitation(token,code,now=Date.now()){
 const started=performance.now(),c=challenge(token,now);await open(code,now);
 const p=await pack(code),k=await keys(),h=new Uint8Array(HEADER),secret=random(32);
 h.set(magic);h.set(c.subarray(8,24),8);h.set(await raw(k.publicKey),24);h.set(random(12),89);
 try{
 const key=await derive(k.privateKey,c.subarray(24),c,h,secret);
 const ciphertext=new Uint8Array(await crypto.subtle.encrypt({name:'AES-GCM',iv:h.subarray(89,101),additionalData:join(c,h),tagLength:128},key,p));
 const finishedAt=now+Math.ceil(performance.now()-started);challenge(token,finishedAt);await open(code,finishedAt);
 return {visual:join(h,ciphertext),audio:join(audioMagic,c.subarray(8,24),secret)};
 }finally{secret.fill(0);p.fill(0);}
}
// Laboratory audio: 56 bytes, 16-FSK, 24 kHz, 5 ms symbols, fixed preamble.
// No raw microphone alignment, FEC or compressed-audio claim.
export const RATE=24000,SAMPLES=120;
const PRE=[15,0,15,0,3,12,6,9,15,0,5,10,2,13,7,8];
const sin=Array.from({length:16},(_,k)=>Float64Array.from({length:SAMPLES},(_,i)=>Math.sin(2*Math.PI*(k+5)*i/SAMPLES)));
const cos=Array.from({length:16},(_,k)=>Float64Array.from({length:SAMPLES},(_,i)=>Math.cos(2*Math.PI*(k+5)*i/SAMPLES)));
export function modulateShare(bytes){
 if(!(bytes instanceof Uint8Array)||bytes.length!==56||!equal(bytes.subarray(0,8),audioMagic))throw Error('audio fragment');
 const symbols=[...PRE];for(const b of bytes)symbols.push(b>>4,b&15);
 const out=new Float32Array(symbols.length*SAMPLES);
 symbols.forEach((s,k)=>{for(let i=0;i<SAMPLES;i++)out[k*SAMPLES+i]=.35*sin[s][i];});return out;
}
export function demodulateShare(samples){
 if(!(samples instanceof Float32Array)||samples.length!==(PRE.length+112)*SAMPLES)throw Error('audio length');
 let at=0;
 const next=()=>{
  let best=-1,high=0,second=0;
  for(let k=0;k<16;k++){let a=0,b=0;for(let i=0;i<SAMPLES;i++){a+=samples[at+i]*sin[k][i];b+=samples[at+i]*cos[k][i];}const p=a*a+b*b;if(p>high){second=high;high=p;best=k;}else second=Math.max(second,p);}
  at+=SAMPLES;if(best<0||high<.04||high<4*second)throw Error('uncertain symbol');return best;
 };
 for(const s of PRE)if(next()!==s)throw Error('audio preamble');
 const out=new Uint8Array(56);for(let i=0;i<56;i++)out[i]=next()*16+next();
 if(!equal(out.subarray(0,8),audioMagic))throw Error('audio magic');return out;
}
