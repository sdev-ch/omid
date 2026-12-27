// Copyright (c) 2026 SDEV / AIO contributors. Original project: https://github.com/sdev-ch/omid
// SPDX-License-Identifier: AGPL-3.0-only
// Current combined distribution; prior MIT grants remain valid for previously licensed material. See LICENSING.md.

import {seal,sealBoundAnswer,requireBoundAnswer,open,publicKey,fingerprint,sessionId,validatePacket,validateSdp,allowedCandidatePair,MAX_BUFFERED_BYTES} from './protocol.mjs';
import {loadIdentity,consumeOffer} from './identity.mjs';
import {catalogs,locale} from './locales.mjs';
import {mountPairTest} from './pair-test.mjs';
const $=id=>document.getElementById(id);
const read=(key,fallback)=>{try{return localStorage.getItem(key)||fallback;}catch{return fallback;}};
const save=(key,value)=>{try{localStorage.setItem(key,value);}catch{}};
let lang=locale(read('omid-language',navigator.language.split('-')[0]));
let identity=null, pc=null, channel=null, stream=null, remoteStream=null, pending=null, session=null, mode='text', busy=false, phase='idle', statusKey='ready', statusState='idle', peerKey=null;
let seen=new Set(), receipts=new Map(), generation=0, deadline=0, earlyPackets=[], inspecting=false,ownOffer=null;
let micWanted=true,camWanted=true;
let journey='home',settingsOpen=false,everConnected=false;
const publicHome='https://sdev-ch.github.io/omid/';
const inviteLink=code=>publicHome+'#invite='+code;
function decodeInput(value){const s=value.trim();const prefix=publicHome+'#invite=';const raw=s.startsWith(prefix)?s.slice(prefix.length):s;if(raw.length<=262144&&/^OMP1\.[A-Za-z0-9_-]+$/.test(raw))return raw;throw Error('invitation format');}
function renderJourney(){const connected=phase==='connected'||(everConnected&&phase==='checking');const pair=!connected&&(journey!=='home'||busy||phase!=='idle'||!!pending);$('home').hidden=settingsOpen||connected||pair;$('pairPane').hidden=settingsOpen||!pair;$('chatPane').hidden=settingsOpen||!connected;$('settingsPane').hidden=!settingsOpen;$('settingsToggle').setAttribute('aria-expanded',String(settingsOpen));$('chooseMode').hidden=journey!=='new'||phase!=='idle'||!!pending;$('shareStep').hidden=!!pending||!$('out').value||!['offered','answering'].includes(phase);$('receiveStep').hidden=!!pending||busy||!(journey==='join'&&phase==='idle'||phase==='offered');$('shareHeading').textContent=t(phase==='offered'?'sendInvitation':'sendReply');$('shareExplanation').textContent=t(phase==='offered'?'sendInvitationHelp':'sendReplyHelp');$('receiveHeading').textContent=t(phase==='offered'?'getReply':'getInvitation');$('receiveExplanation').textContent=t(phase==='offered'?'getReplyHelp':'getInvitationHelp');$('copy').textContent=t(phase==='offered'?'copyLink':'copyReply');$('stepNumber').textContent=t(pending?'stepTwo':phase==='offered'||phase==='answering'?'stepThree':'stepOne');$('myVerifyCode').textContent=$('identity').textContent;$('shareNative').hidden=typeof navigator.share!=='function'||phase!=='offered';$('showOwnCode').hidden=!['offered','answering'].includes(phase);$('ownCodeShare').textContent=$('identity').textContent;}
function mediaGate(){const allowed=phase==='connected'&&!!peerKey&&pc?.connectionState==='connected';for(const track of stream?.getTracks()||[])track.enabled=allowed&&(track.kind==='audio'?micWanted:camWanted);$('remoteVideo').srcObject=allowed?remoteStream:null;$('mic').disabled=!allowed;$('cam').disabled=!allowed;}
const t=key=>{if(!Object.hasOwn(catalogs[lang],key))throw Error('Missing translation: '+key);return catalogs[lang][key];};
function nextAction(){const key=pending?'nextVerify':busy?'nextBusy':phase==='offered'?'nextOffer':phase==='answering'?'nextAnswer':phase==='checking'?'nextChecking':phase==='connected'?'nextConnected':'nextIdle';$('nextAction').textContent=t(key);renderJourney();}
function status(key,state='idle'){statusKey=key;statusState=state;$('status').textContent=t(key);$('status').dataset.state=state;nextAction();}
function translate(){document.documentElement.lang=lang;document.documentElement.dir=lang==='ar'?'rtl':'ltr';$('lang').value=lang;document.querySelectorAll('[data-i]').forEach(el=>el.textContent=t(el.dataset.i));document.querySelectorAll('[data-placeholder]').forEach(el=>el.placeholder=t(el.dataset.placeholder));document.querySelectorAll('[data-receipt]').forEach(el=>el.textContent=t(el.dataset.receipt));document.querySelectorAll('[data-aria]').forEach(el=>el.setAttribute('aria-label',t(el.dataset.aria)));document.querySelectorAll('[data-title]').forEach(el=>el.title=t(el.dataset.title));$('messages').dataset.empty=t('chatEmpty');if(pending)$('verifyMode').textContent=t(pending.mode);status(statusKey,statusState);window.dispatchEvent(new Event('omid-language-change'));}
function controls(){const available=!!identity&&!busy;const connected=channel?.readyState==='open'&&phase==='connected';$('offer').disabled=!available||phase!=='idle'||!!pending;$('mode').disabled=!available||phase!=='idle'||!!pending;$('accept').disabled=!available||!!pending||!['idle','offered'].includes(phase);$('close').disabled=false;$('confirm').disabled=!available||!pending||!$('verified').checked;$('cancel').disabled=busy;$('message').disabled=!connected||busy;$('send').disabled=!connected||busy;$('copy').disabled=!$('out').value;$('copyId').disabled=!identity;$('startNew').disabled=!available;$('startJoin').disabled=!available;$('pasteCode').disabled=$('accept').disabled;nextAction();}
function clearVerification(){pending=null;$('verifyBox').hidden=true;$('verified').checked=false;$('peerFingerprint').textContent='';$('verifyMode').textContent='';}
function reset(key='closed'){generation++;journey='home';settingsOpen=false;everConnected=false;$('manualPaste').open=false;$('showOwnCode').open=false;ownOffer=null;micWanted=camWanted=true;window.dispatchEvent(new Event('omid-pair-reset'));deadline=0;earlyPackets=[];const old=pc;pc=null;const dc=channel;channel=null;if(dc){dc.onopen=dc.onclose=dc.onmessage=dc.onerror=null;try{dc.close();}catch{}}if(old){old.ontrack=old.onconnectionstatechange=old.ondatachannel=null;try{old.close();}catch{}}if(stream)stream.getTracks().forEach(track=>track.stop());stream=null;remoteStream=null;for(const id of ['remoteVideo','localVideo'])$(id).srcObject=null;$('media').hidden=true;clearVerification();session=null;peerKey=null;phase='idle';seen.clear();receipts.clear();$('copyFallback').value='';$('copyFallback').hidden=true;$('out').value='';$('out').classList.add('sr');$('out').setAttribute('aria-hidden','true');$('out').tabIndex=-1;$('in').value='';$('messages').replaceChildren();$('message').value='';$('stats').textContent='';$('pairType').textContent='—';status(key,['failed','error','expired','replay','unsafePath'].includes(key)?'error':'idle');mediaGate();controls();}
async function run(fn){if(busy||!identity)return;busy=true;const g=generation;const guard=()=>{if(g!==generation)throw Error('cancelled operation');};controls();try{await fn(guard);}catch(error){if(g===generation){console.warn('Ømid operation failed:',error?.name||'Error');reset('error');}}finally{busy=false;controls();}}
async function copy(value,input){const g=generation;try{await navigator.clipboard.writeText(value);if(g===generation)status('copied',phase==='connected'?'connected':'idle');}catch{if(g!==generation)return;if(input){if(input===$('out')){input=$('copyFallback');input.value=value;input.hidden=false;}input.focus();input.select();}status('copyError');}}
function candidateGathering(p){if(p.iceGatheringState==='complete')return Promise.resolve();return new Promise((resolve,reject)=>{const done=()=>{if(p.iceGatheringState==='complete'){cleanup();resolve();}};const cleanup=()=>{clearTimeout(timer);p.removeEventListener('icegatheringstatechange',done);};const timer=setTimeout(()=>{cleanup();reject(Error('ICE gathering timeout'));},15000);p.addEventListener('icegatheringstatechange',done);done();});}
async function localDescription(p,kind){await p.setLocalDescription(kind==='offer'?await p.createOffer():await p.createAnswer());await candidateGathering(p);if(p!==pc)throw Error('cancelled peer');if(!p.localDescription?.sdp)throw Error('missing SDP');return validateSdp(p.localDescription.sdp,mode);}
function stopMedia(){if(stream)stream.getTracks().forEach(track=>track.stop());stream=null;$('localVideo').srcObject=null;}
function failed(key='failed'){reset(key);}
function bubble(body,mine,id){const box=document.createElement('div');box.className='bubble'+(mine?' mine':'');const text=document.createElement('span');text.textContent=body;box.append(text);if(mine){const note=document.createElement('small');note.className='receipt';note.dataset.receipt='sent';note.textContent=t('sent');box.append(note);receipts.set(id,note);}const log=$('messages');log.append(box);while(log.children.length>500){const first=log.firstElementChild;for(const [key,note] of receipts){if(first.contains(note))receipts.delete(key);}first.remove();}log.scrollTop=log.scrollHeight;}
function onPacket(event){try{const p=validatePacket(event.data);if(p.t==='ack'){const note=receipts.get(p.id);if(note){note.dataset.receipt='received';note.textContent=t('received');}return;}if(!seen.has(p.id)){if(seen.size>=10000){failed();return;}seen.add(p.id);bubble(p.body,false,p.id);}if(channel?.readyState==='open'&&channel.bufferedAmount<MAX_BUFFERED_BYTES)channel.send(JSON.stringify({t:'ack',id:p.id}));}catch{/* Ignore malformed or oversized peer packets. */}}
function bindChannel(dc){if(dc.label!=='omid-v1'||channel){dc.close();return;}channel=dc;const current=generation;const active=()=>current===generation&&channel===dc;dc.onopen=()=>{if(!active())return;phase='checking';deadline=Math.min(deadline||Infinity,Date.now()+15000);status('checking');controls();void inspect();};dc.onmessage=e=>{if(!active())return;if(phase==='connected'){onPacket(e);return;}if(typeof e.data!=='string'||e.data.length>30000||earlyPackets.length>=16){failed();return;}earlyPackets.push(e);};dc.onclose=()=>{if(active()&&phase!=='failed')failed();};dc.onerror=()=>{if(active()&&phase!=='failed')failed();};if(dc.readyState==='open')dc.onopen();}
async function makePeer(selected){mode=selected;const p=new RTCPeerConnection({iceServers:[],iceTransportPolicy:'all',bundlePolicy:'max-bundle'});pc=p;const current=generation;const active=()=>current===generation&&pc===p;p.onconnectionstatechange=()=>{if(!active())return;if(p.connectionState==='failed'||p.connectionState==='closed')failed();else if(p.connectionState==='disconnected'){if(phase==='connected'){phase='checking';deadline=Date.now()+15000;}status('checking');mediaGate();controls();}else if(p.connectionState==='connected'&&channel?.readyState==='open'){void inspect();}};p.ondatachannel=e=>{if(active())bindChannel(e.channel);else e.channel.close();};p.ontrack=e=>{if(!active()||mode==='text'||(mode==='audio'&&e.track.kind!=='audio'))return;if(!remoteStream)remoteStream=new MediaStream();if(!remoteStream.getTracks().some(track=>track.id===e.track.id))remoteStream.addTrack(e.track);mediaGate();$('media').hidden=false;};if(mode!=='text'){status('mediaAsk');if(!navigator.mediaDevices?.getUserMedia)throw Error('media unavailable');const acquired=await navigator.mediaDevices.getUserMedia({audio:true,video:mode==='video'});if(!active()){acquired.getTracks().forEach(track=>track.stop());throw Error('cancelled session');}stream=acquired;for(const track of stream.getTracks()){track.enabled=false;p.addTrack(track,stream);}mediaGate();$('localVideo').srcObject=stream;$('media').hidden=false;$('cam').hidden=mode!=='video';}return p;}
$('offer').onclick=()=>run(async guard=>{if(phase!=='idle'||pending)return;status('working');session=sessionId();deadline=Date.now()+120000;const p=await makePeer($('mode').value);guard();bindChannel(p.createDataChannel('omid-v1',{ordered:true}));const sdp=await localDescription(p,'offer');guard();const code=await seal(identity,'offer',session,mode,sdp);const e=await open(code);guard();ownOffer=e;$('out').value=code;deadline=e.expires;phase='offered';status('offerReady');});
$('accept').onclick=()=>run(async guard=>{let e;try{e=await open(decodeInput($('in').value));if(e.key===await publicKey(identity))throw Error('self');if(e.kind==='answer')requireBoundAnswer(e,ownOffer);}catch{guard();status('error','error');return;}guard();if((e.kind==='offer'&&phase!=='idle')||(e.kind==='answer'&&(phase!=='offered'||e.session!==session||e.mode!==mode))){status('wrong','error');return;}const fp=await fingerprint(e.key);guard();pending=e;$('verifyMode').textContent=t(e.mode);$('peerFingerprint').textContent=fp;$('verifyBox').hidden=false;$('verified').checked=false;status('verifyPending');$('confirm').focus();});
$('verified').onchange=controls;
$('cancel').onclick=()=>{clearVerification();status(phase==='offered'?'offerReady':'ready');controls();};
$('confirm').onclick=()=>run(async guard=>{const e=pending;if(!e||!$('verified').checked||e.expires<Date.now())throw Error('verification');clearVerification();peerKey=e.key;$('in').value='';status('working');if(e.kind==='offer'){const accepted=await consumeOffer(e);guard();if(!accepted){peerKey=null;status('replay','error');return;}session=e.session;deadline=e.expires;const p=await makePeer(e.mode);guard();if(Date.now()>deadline)throw Error('expired');await p.setRemoteDescription({type:'offer',sdp:e.sdp});guard();const answer=await localDescription(p,'answer');guard();const code=await sealBoundAnswer(identity,e,answer);guard();if(Date.now()>e.expires)throw Error('expired');$('out').value=code;if(!['connected','checking'].includes(phase))phase='answering';if(phase!=='connected')status('answerReady');}else{requireBoundAnswer(e,ownOffer);if(!deadline||Date.now()>deadline){failed('expired');return;}await pc.setRemoteDescription({type:'answer',sdp:e.sdp});guard();if(!['connected','checking'].includes(phase)){phase='answering';status('checking');}}});
$('close').onclick=()=>reset();$('leaveChat').onclick=()=>reset();
$('startNew').onclick=()=>{journey='new';controls();};$('startJoin').onclick=()=>{journey='join';controls();};
$('settingsToggle').onclick=()=>{settingsOpen=!settingsOpen;renderJourney();};$('settingsClose').onclick=()=>{settingsOpen=false;renderJourney();};
$('shareNative').onclick=async()=>{const g=generation;if(phase!=='offered'||!$('out').value)return;try{await navigator.share({title:'Ømid',url:inviteLink($('out').value)});}catch{if(g===generation)status('shareCancelled');}};
$('copy').onclick=()=>{const value=$('out').value;if(value)void copy(phase==='offered'?inviteLink(value):value,$('out'));};
$('pasteCode').onclick=async()=>{const g=generation;try{const value=decodeInput(await navigator.clipboard.readText());if(g!==generation||$('pasteCode').disabled)return;$('in').value=value;$('accept').click();}catch{if(g===generation){$('manualPaste').open=true;$('in').focus();status('pasteManual');}}};
$('copyId').onclick=()=>copy($('identity').textContent);
$('composer').onsubmit=e=>{e.preventDefault();const body=$('message').value.trim();if(!body||body.length>4000||channel?.readyState!=='open'||phase!=='connected')return;if(channel.bufferedAmount>=MAX_BUFFERED_BYTES){status('bufferFull','error');return;}const id=crypto.randomUUID();try{channel.send(JSON.stringify({t:'text',id,body}));bubble(body,true,id);$('message').value='';$('message').focus();}catch{failed();}};
$('mic').onclick=()=>{micWanted=!micWanted;mediaGate();};
$('cam').onclick=()=>{camWanted=!camWanted;mediaGate();};
$('lang').onchange=()=>{lang=locale($('lang').value);save('omid-language',lang);translate();};
const savedTheme=read('omid-theme','');if(['dark','light'].includes(savedTheme))document.documentElement.dataset.theme=savedTheme;
$('theme').onclick=()=>{const current=document.documentElement.dataset.theme||(matchMedia('(prefers-color-scheme: light)').matches?'light':'dark');const next=current==='light'?'dark':'light';document.documentElement.dataset.theme=next;save('omid-theme',next);};
async function inspect(){
 const p=pc;if(!p||inspecting)return;
 if(deadline&&Date.now()>deadline){failed(phase==='offered'||phase==='answering'?'expired':'failed');return;}
 inspecting=true;
 try{
  const stats=await p.getStats();if(p!==pc)return;
  let pair;
  for(const item of stats.values())if(item.type==='transport'&&item.selectedCandidatePairId){pair=stats.get(item.selectedCandidatePairId);if(pair)break;}
  if(!pair)for(const item of stats.values())if(item.type==='candidate-pair'&&item.state==='succeeded'&&item.nominated){pair=item;break;}
  const local=pair&&stats.get(pair.localCandidateId),remote=pair&&stats.get(pair.remoteCandidateId);
  const types=[local?.candidateType,remote?.candidateType];
  if(types.every(Boolean)&&!allowedCandidatePair(...types)){failed('unsafePath');return;}
  const verified=allowedCandidatePair(...types)&&p.connectionState==='connected'&&channel?.readyState==='open'&&!!peerKey;
  $('pairType').textContent=types.every(Boolean)?types.join(' / '):'—';
  const rtt=typeof pair?.currentRoundTripTime==='number'?Math.round(pair.currentRoundTripTime*1000):null;
  $('stats').textContent=[local?.protocol?.toUpperCase(),rtt===null?'':rtt+' ms RTT'].filter(Boolean).join(' · ');
  if(verified){
   const changed=phase!=='connected';phase='connected';everConnected=true;deadline=0;mediaGate();
   if(changed){status('connected','connected');controls();const queue=earlyPackets;earlyPackets=[];for(const packet of queue){if(pc!==p)break;onPacket(packet);}}
  }else if(phase==='connected'){phase='checking';deadline=Date.now()+15000;status('checking');mediaGate();controls();}
 }catch{if(p===pc&&phase==='connected'){phase='checking';deadline=Date.now()+15000;status('checking');mediaGate();controls();}}finally{inspecting=false;}
}
setInterval(inspect,500);
window.addEventListener('pagehide',()=>reset());
window.addEventListener('omid-background',()=>{if(stream||busy||pc&&mode!=='text')reset();else window.dispatchEvent(new Event('omid-pair-reset'));});
$('diagnose').onclick=()=>{
 const types=$('pairType').textContent;
 const safePair=/^(host|prflx) \/ (host|prflx)$/.test(types)?types:'unverified';
 const report={version:'0.1.0',profile:'OMP1-WebRTC',secureContext:isSecureContext,webRTC:!!globalThis.RTCPeerConnection,webCrypto:!!globalThis.crypto?.subtle,phase,mode,observedCandidateTypes:safePair,configuredIceServers:0,configuredApplicationRelays:0};
 $('diagnostic').value=JSON.stringify(report,null,2);$('diagnostic').hidden=false;$('copyDiagnostic').hidden=false;
};
$('copyDiagnostic').onclick=()=>copy($('diagnostic').value,$('diagnostic'));
mountPairTest({identity:()=>identity,t,canRun:()=>!busy&&!pending&&['idle','offered','answering'].includes(phase),receiveCode:code=>{$('in').value=code;journey='join';settingsOpen=false;$('manualPaste').open=true;renderJourney();}});
$('nativeEntry').hidden=location.hostname!=='appassets.androidplatform.net';
function takeHash(){const hash=location.hash;if(hash)history.replaceState(null,'',location.pathname+location.search);return hash;}
let initialHash=takeHash();
async function importHash(hash){
 if(!hash||!hash.startsWith('#invite='))return;
 if(!identity||busy||pending||phase!=='idle'){status('wrong','error');return;}
 const g=generation;
 try{const code=decodeInput(publicHome+hash),e=await open(code);if(g!==generation||busy||pending||phase!=='idle')return;if(e.kind!=='offer')throw Error('reply link');$('in').value=code;journey='join';settingsOpen=false;controls();$('accept').click();}catch{if(g===generation)status('error','error');}
}
window.addEventListener('hashchange',()=>{const hash=takeHash();if(!identity){initialHash=hash;return;}void importHash(hash);});
translate();controls();
(async()=>{try{if(!isSecureContext||!globalThis.crypto?.subtle||!globalThis.RTCPeerConnection)throw Error('unsupported');identity=await loadIdentity();$('identity').textContent=await fingerprint(await publicKey(identity));status('ready');controls();const hash=initialHash;initialHash='';await importHash(hash);}catch{identity=null;status('unsupported','error');}finally{controls();}})();
