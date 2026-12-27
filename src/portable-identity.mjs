// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
// New opt-in portable browser identity. Never exports existing nonextractable keys.
import {b64,unb64,publicKey} from './protocol.mjs';
const enc=new TextEncoder(),MAGIC=enc.encode('OMIDKEY1'),HEADER=20;
const random=n=>crypto.getRandomValues(new Uint8Array(n));
const alg={name:'ECDSA',namedCurve:'P-256'},signAlg={name:'ECDSA',hash:'SHA-256'};
const eq=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);
function join(...p){const b=new Uint8Array(p.reduce((n,x)=>n+x.length,0));let at=0;for(const x of p){b.set(x,at);at+=x.length;}return b;}
async function aes(secret,uses){if(!(secret instanceof Uint8Array)||secret.length!==32)throw Error('recovery secret');return crypto.subtle.importKey('raw',secret,{name:'AES-GCM'},false,uses);}
async function validatePair(identity){
 const test=random(32),sig=await crypto.subtle.sign(signAlg,identity.privateKey,test);
 if(!await crypto.subtle.verify(signAlg,identity.publicKey,sig,test))throw Error('identity mismatch');
 return identity;
}
export async function createPortableIdentity(){
 const pair=await crypto.subtle.generateKey(alg,true,['sign','verify']),secret=random(32),iv=random(12),h=join(MAGIC,iv);
 const spki=new Uint8Array(await crypto.subtle.exportKey('spki',pair.publicKey)),pkcs8=new Uint8Array(await crypto.subtle.exportKey('pkcs8',pair.privateKey));
 const size=new Uint8Array(4),v=new DataView(size.buffer);v.setUint16(0,spki.length);v.setUint16(2,pkcs8.length);
 const clear=join(size,spki,pkcs8);
 try{
  const backup=join(h,new Uint8Array(await crypto.subtle.encrypt({name:'AES-GCM',iv,additionalData:h,tagLength:128},await aes(secret,['encrypt']),clear)));
  const identity=await validatePair({publicKey:await crypto.subtle.importKey('spki',spki,alg,true,['verify']),privateKey:await crypto.subtle.importKey('pkcs8',pkcs8,alg,false,['sign'])});
  return {identity,backup,recoveryCode:'OMKR1.'+b64(secret),publicKey:await publicKey(identity)};
 }finally{secret.fill(0);pkcs8.fill(0);clear.fill(0);}
}
export async function restorePortableIdentity(backup,recoveryCode){
 if(!(backup instanceof Uint8Array)||backup.length<HEADER+16+4||backup.length>2048||!eq(backup.subarray(0,8),MAGIC)||typeof recoveryCode!=='string'||recoveryCode.length!==49||!recoveryCode.startsWith('OMKR1.'))throw Error('backup format');
 const secret=unb64(recoveryCode.slice(6)),copy=backup.slice(),header=copy.subarray(0,HEADER);
 let clear;
 try{
  clear=new Uint8Array(await crypto.subtle.decrypt({name:'AES-GCM',iv:header.subarray(8),additionalData:header,tagLength:128},await aes(secret,['decrypt']),copy.subarray(HEADER)));
  if(clear.length<4)throw Error('backup bounds');
  const v=new DataView(clear.buffer),a=v.getUint16(0),b=v.getUint16(2);
  if(!a||!b||a>256||b>512||clear.length!==4+a+b)throw Error('backup bounds');
  return await validatePair({publicKey:await crypto.subtle.importKey('spki',clear.subarray(4,4+a),alg,true,['verify']),privateKey:await crypto.subtle.importKey('pkcs8',clear.subarray(4+a),alg,false,['sign'])});
 }finally{secret.fill(0);clear?.fill(0);}
}
