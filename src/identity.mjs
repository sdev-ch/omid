import {newIdentity} from './protocol.mjs';
function request(r){return new Promise((resolve,reject)=>{r.onsuccess=()=>resolve(r.result);r.onerror=()=>reject(r.error);});}
async function database(){const r=indexedDB.open('omid-identity-v1',2);r.onupgradeneeded=()=>{const db=r.result;if(!db.objectStoreNames.contains('keys'))db.createObjectStore('keys');if(!db.objectStoreNames.contains('usedOffers'))db.createObjectStore('usedOffers').createIndex('expires','expires');};return request(r);}
export async function loadIdentity(){const db=await database();try{const old=await request(db.transaction('keys').objectStore('keys').get('identity'));if(old)return old;const generated=await newIdentity();return await new Promise((resolve,reject)=>{const tx=db.transaction('keys','readwrite'),store=tx.objectStore('keys');let value;const g=store.get('identity');g.onsuccess=()=>{value=g.result||generated;if(!g.result)store.put(value,'identity');};tx.oncomplete=()=>resolve(value);tx.onerror=()=>reject(tx.error);tx.onabort=()=>reject(tx.error);});}finally{db.close();}}
// Atomic across tabs sharing this browser profile. Store only a digest, no SDP or raw address.
export async function consumeOffer(offer,now=Date.now()){
 if(offer.kind!=='offer'||offer.expires<now)throw Error('expired offer');
 const bytes=new TextEncoder().encode(offer.key+':'+offer.session);
 const digest=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),b=>b.toString(16).padStart(2,'0')).join('');
 const db=await database();
 try{return await new Promise((resolve,reject)=>{
  const tx=db.transaction('usedOffers','readwrite'),store=tx.objectStore('usedOffers');
  let accepted=false;
  const cursor=store.index('expires').openCursor(IDBKeyRange.upperBound(now-1));
  cursor.onsuccess=()=>{const entry=cursor.result;if(entry){entry.delete();entry.continue();return;}const count=store.count();count.onsuccess=()=>{if(count.result>=2048)return;const get=store.get(digest);get.onsuccess=()=>{if(get.result)return;store.add({expires:offer.expires},digest);accepted=true;};};};
  tx.oncomplete=()=>resolve(accepted);tx.onerror=()=>reject(tx.error);tx.onabort=()=>reject(tx.error);
 });}finally{db.close();}
}
