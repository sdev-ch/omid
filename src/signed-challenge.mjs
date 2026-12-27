// SDEV / AIO · SPDX-License-Identifier: AGPL-3.0-only
// Authenticate the ephemeral recipient key before disclosing invitation metadata.
import {b64,unb64,publicKey,fingerprint} from './protocol.mjs';
import {createSplitReceiver,splitInvitation} from './split.mjs';
const enc=new TextEncoder(),dec=new TextDecoder('utf-8',{fatal:true}),alg={name:'ECDSA',hash:'SHA-256'};
export async function signedReceiver(identity,now=Date.now()){
 const r=await createSplitReceiver(now);
 try{
  const p=['OMSC2',r.challenge,await publicKey(identity)];
  const sig=b64(await crypto.subtle.sign(alg,identity.privateKey,enc.encode(JSON.stringify(p))));
  return Object.freeze({challenge:'OMSC2.'+b64(enc.encode(JSON.stringify({p,sig}))),expires:r.expires,receive:r.receive,close:r.close});
 }catch(e){r.close();throw e;}
}
export async function inspectChallenge(code,now=Date.now()){
 if(typeof code!=='string'||code.length>1024||!code.startsWith('OMSC2.'))throw Error('signed challenge format');
 const v=JSON.parse(dec.decode(unb64(code.slice(6))));
 if(!v||Object.keys(v).sort().join(',')!=='p,sig'||!Array.isArray(v.p)||v.p.length!==3||v.p[0]!=='OMSC2'||typeof v.p[1]!=='string'||v.p[1].length!==125||!v.p[1].startsWith('OMSC1.')||typeof v.p[2]!=='string'||v.p[2].length>256)throw Error('signed challenge shape');
 const raw=unb64(v.p[1].slice(6));if(raw.length!==89||raw[24]!==4)throw Error('challenge bounds');
 const expiry=Number(new DataView(raw.buffer).getBigUint64(0));
 if(!Number.isSafeInteger(expiry)||expiry<=now||expiry>now+130000)throw Error('challenge expiry');
 const key=await crypto.subtle.importKey('spki',unb64(v.p[2]),{name:'ECDSA',namedCurve:'P-256'},false,['verify']);
 const sig=unb64(v.sig);if(sig.length!==64||!await crypto.subtle.verify(alg,key,sig,enc.encode(JSON.stringify(v.p))))throw Error('challenge signature');
 return Object.freeze({raw:v.p[1],key:v.p[2],fingerprint:await fingerprint(v.p[2]),expires:expiry});
}
export async function protectInvitation(challenge,code,verifiedFingerprint,now=Date.now()){
 const verified=await inspectChallenge(challenge,now);
 if(typeof verifiedFingerprint!=='string'||verifiedFingerprint!==verified.fingerprint)throw Error('recipient not independently verified');
 return splitInvitation(verified.raw,code,now);
}
