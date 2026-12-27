// SDEV / AIO · SPDX-License-Identifier: AGPL-3.0-only
// Explicit manual carrier laboratory. No automatic connection, network or sensor capture.
import {b64,unb64,MAX_CODE} from './protocol.mjs';
import {signedReceiver,inspectChallenge,protectInvitation} from './signed-challenge.mjs';
const $=id=>document.getElementById(id);
export function mountPairTest({identity,t,canRun,receiveCode}){
 let receiver=null,epoch=0,active=false,timer=null;
 const buttons=['splitNew','splitInspect','splitMake','splitRead'];
 const fields=['splitChallengeOut','splitChallengeIn','splitExpected','splitVisualOut','splitSoundOut','splitVisualIn','splitSoundIn'];
 let statusKey='splitReady';const status=k=>{statusKey=k;$('splitStatus').textContent=t(k);};window.addEventListener('omid-language-change',()=>status(statusKey));
 function clear(k='splitReady'){
  epoch++;clearTimeout(timer);receiver?.close();receiver=null;
  for(const id of fields)$(id).value='';
  $('splitRecipient').textContent='';status(k);
 }
 function run(fn){if(active||!identity()||!canRun())return;active=true;const e=epoch;const guard=()=>{if(e!==epoch||!canRun())throw Error('cancelled');};for(const id of buttons)$(id).disabled=true;
  void (async()=>{try{await fn(guard);}catch{if(e===epoch)status('splitError');}finally{active=false;for(const id of buttons)$(id).disabled=false;}})();
 }
 $('splitNew').onclick=()=>{if(active||!identity()||!canRun())return;clear();run(async guard=>{
   const r=await signedReceiver(identity());try{guard();}catch(e){r.close();throw e;}receiver=r;$('splitChallengeOut').value=r.challenge;
   timer=setTimeout(()=>clear('splitExpired'),Math.max(0,r.expires-Date.now()));status('splitChallengeReady');
 });};
 $('splitInspect').onclick=()=>run(async guard=>{const verified=await inspectChallenge($('splitChallengeIn').value.trim());guard();$('splitRecipient').textContent=verified.fingerprint;$('splitExpected').value='';status('splitVerify');});
 $('splitMake').onclick=()=>run(async guard=>{
  const expected=$('splitExpected').value.trim().toUpperCase().replace(/\s+/g,' ');
  const p=await protectInvitation($('splitChallengeIn').value.trim(),$('out').value,expected);
  try{guard();$('splitVisualOut').value=b64(p.visual);$('splitSoundOut').value=b64(p.audio);status('splitCreated');clearTimeout(timer);timer=setTimeout(()=>clear('splitExpired'),120000);}
  finally{p.audio.fill(0);}
 });
 $('splitRead').onclick=()=>run(async guard=>{
  if(!receiver||$('splitVisualIn').value.length>Math.ceil((MAX_CODE+200)*4/3)||$('splitSoundIn').value.length!==75)throw Error('carrier limits');
  const a=unb64($('splitSoundIn').value.trim()),v=unb64($('splitVisualIn').value.trim());try{
   const code=await receiver.receive(v,a);guard();receiveCode(code);clear('splitDecoded');
  }finally{a.fill(0);}
 });
 $('splitClear').onclick=()=>clear();
 $('splitChallengeIn').oninput=()=>{$('splitRecipient').textContent='';$('splitExpected').value='';};
 for(const button of document.querySelectorAll('[data-split-copy]'))button.onclick=async()=>{const input=$(button.dataset.splitCopy);if(!input.value)return;try{await navigator.clipboard.writeText(input.value);status('copied');}catch{input.focus();input.select();status('copyError');}};
 window.addEventListener('omid-pair-reset',()=>clear());
 window.addEventListener('pagehide',()=>clear());
 clear();
}
