// Copyright (c) 2026 SDEV / AIO contributors. Original project: https://github.com/sdev-ch/omid
// SPDX-License-Identifier: AGPL-3.0-only
// Current combined distribution; prior MIT grants remain valid for previously licensed material. See LICENSING.md.

// OMP/1: signed, bounded invitation envelopes. No network calls.
export const MAX_CODE = 262144, TTL = 600000, MAX_BODY = 4000;
const enc = new TextEncoder(), dec = new TextDecoder('utf-8',{fatal:true});
export function b64(bytes){let s='';for(const b of new Uint8Array(bytes))s+=String.fromCharCode(b);return btoa(s).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');}
export function unb64(s){if(typeof s!=='string'||!s.length||!/^[A-Za-z0-9_-]+$/.test(s)||s.length%4===1)throw Error('encoding');const raw=atob(s.replaceAll('-','+').replaceAll('_','/'));const bytes=Uint8Array.from(raw,c=>c.charCodeAt(0));if(b64(bytes)!==s)throw Error('noncanonical encoding');return bytes;}
export async function newIdentity(){return crypto.subtle.generateKey({name:'ECDSA',namedCurve:'P-256'},false,['sign','verify']);}
export async function publicKey(identity){return b64(await crypto.subtle.exportKey('spki',identity.publicKey));}
export async function fingerprint(key){const bytes=new Uint8Array(await crypto.subtle.digest('SHA-256',unb64(key)));return Array.from(bytes,b=>b.toString(16).padStart(2,'0')).join('').toUpperCase().match(/.{4}/g).join(' ');}
export function sessionId(){return b64(crypto.getRandomValues(new Uint8Array(16)));}
// Validate the actual candidate type field, not an arbitrary matching substring.
export function validateSdp(sdp,mode){
  if(typeof sdp!=='string'||sdp.length>120000||!sdp.startsWith('v=0\r\n')&&!sdp.startsWith('v=0\n')||/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]|\r(?!\n)/.test(sdp))throw Error('SDP');
  const lines=sdp.split(/\r?\n/), media=[], fingerprints=[];
  for(const line of lines){
    if(/^a=fingerprint:/i.test(line)){
      if(!/^a=fingerprint:sha-256 (?:[0-9A-F]{2}:){31}[0-9A-F]{2}$/i.test(line))throw Error('fingerprint');
      fingerprints.push(line);
    }
    if(/^k=|^a=(?:crypto|key-mgmt):/i.test(line))throw Error('unsupported keying');
    if(/^a=candidate:/i.test(line)){
      const fields=line.slice(12).trim().split(/\s+/);
      if(fields.length<8||(fields.length-8)%2||!fields[0]||!/^[12]$/.test(fields[1])||!/^(udp|tcp)$/i.test(fields[2])||!/^\d+$/.test(fields[3])||!fields[4]||!/^\d+$/.test(fields[5])||Number(fields[5])<1||Number(fields[5])>65535||fields[6].toLowerCase()!=='typ'||fields[7].toLowerCase()!=='host')throw Error('nonhost or malformed candidate');
      for(let i=8;i<fields.length;i+=2)if(fields[i].toLowerCase()==='typ')throw Error('duplicate candidate type');
    }
    if(/^m=/i.test(line)){
      const [kind,port,transport,format]=line.slice(2).split(/\s+/);
      if(!/^\d+$/.test(port)||Number(port)<1||Number(port)>65535)throw Error('media port');
      if(kind==='application'){if(transport!=='UDP/DTLS/SCTP'||format!=='webrtc-datachannel')throw Error('data transport');}
      else if(!['audio','video'].includes(kind)||transport!=='UDP/TLS/RTP/SAVPF')throw Error('media transport');
      media.push(kind);
    }
  }
  if(!fingerprints.length)throw Error('missing fingerprint');
  if(mode!==undefined){
    const expected={text:['application'],audio:['application','audio'],video:['application','audio','video']}[mode];
    if(!expected||media.sort().join(',')!==expected.join(','))throw Error('media mode mismatch');
  }
  return sdp;
}
export function allowedCandidatePair(local,remote){return ['host','prflx'].includes(local)&&['host','prflx'].includes(remote);}
export const MAX_BUFFERED_BYTES=262144;
function validate(p,now){if(!Array.isArray(p)||![8,9].includes(p.length)||p[0]!==1||!['offer','answer'].includes(p[1])||unb64(p[2]).length!==16||!Number.isSafeInteger(p[3])||p[4]!==p[3]+TTL||p[3]>now+60000||p[4]<now||!['text','audio','video'].includes(p[5])||typeof p[6]!=='string'||p[6].length>256)throw Error('envelope');if(p.length===9&&(p[1]!=='answer'||!Array.isArray(p[8])||p[8].length!==2||typeof p[8][0]!=='string'||p[8][0].length!==43||unb64(p[8][0]).length!==32||typeof p[8][1]!=='string'||p[8][1].length>256||!p[8][1].length))throw Error('answer binding');validateSdp(p[7],p[5]);}
async function signEnvelope(identity,p,now){validate(p,now);const s=b64(await crypto.subtle.sign({name:'ECDSA',hash:'SHA-256'},identity.privateKey,enc.encode(JSON.stringify(p))));const code='OMP1.'+b64(enc.encode(JSON.stringify({p,s})));if(code.length>MAX_CODE)throw Error('code size');return code;}
export async function seal(identity,kind,session,mode,sdp,now=Date.now()){if(kind!=='offer')throw Error('use bound answer');return signEnvelope(identity,[1,kind,session,now,now+TTL,mode,await publicKey(identity),sdp],now);}
export async function sealBoundAnswer(identity,offer,sdp,now=Date.now()){
 if(!offer||offer.kind!=='offer'||offer.expires<=now||typeof offer.digest!=='string')throw Error('answer offer');
 return signEnvelope(identity,[1,'answer',offer.session,now,now+TTL,offer.mode,await publicKey(identity),sdp,[offer.digest,offer.key]],now);
}
export function requireBoundAnswer(answer,offer){
 if(!answer||!offer||answer.kind!=='answer'||offer.kind!=='offer'||answer.session!==offer.session||answer.mode!==offer.mode||!answer.binding||answer.binding[0]!==offer.digest||answer.binding[1]!==offer.key)throw Error('answer transcript mismatch');
 return answer;
}
export async function open(code,now=Date.now()){if(typeof code!=='string'||code.length>MAX_CODE||!code.startsWith('OMP1.'))throw Error('code');const v=JSON.parse(dec.decode(unb64(code.slice(5))));if(!v||typeof v!=='object'||Object.keys(v).sort().join(',')!=='p,s')throw Error('shape');validate(v.p,now);const sig=unb64(v.s);if(sig.length!==64)throw Error('signature');const key=await crypto.subtle.importKey('spki',unb64(v.p[6]),{name:'ECDSA',namedCurve:'P-256'},false,['verify']);if(!await crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},key,sig,enc.encode(JSON.stringify(v.p))))throw Error('signature');return {kind:v.p[1],session:v.p[2],mode:v.p[5],key:v.p[6],sdp:v.p[7],expires:v.p[4],digest:b64(await crypto.subtle.digest('SHA-256',enc.encode(code))),binding:v.p[8]||null};}
export function validatePacket(raw){if(typeof raw!=='string'||raw.length>30000)throw Error('packet');const p=JSON.parse(raw);if(!p||typeof p!=='object'||typeof p.id!=='string'||!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(p.id))throw Error('id');if(p.t==='ack'&&Object.keys(p).length===2)return p;if(p.t==='text'&&Object.keys(p).length===3&&typeof p.body==='string'&&p.body.trim()&&p.body.length<=MAX_BODY)return p;throw Error('message');}
