// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
//! Android test adapter: actual shared Rust core, no alternative protocol.
use omid_native::{Identity, contact::Contact, continuity::renewal::{HintPolicy,live::chat::{ChatClient,ChatControl,ChatReceiver,prove_chat}}};
use std::{net::{SocketAddr,TcpListener},sync::Mutex,time::Duration};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
const LIMIT:usize=32768;
const QUERY:&str="OMID-FIELD-QUERY-1";
const REPLY:&str="OMID-FIELD-REPLY-1";
static IDENTITY:Mutex<Option<Identity>>=Mutex::new(None);
static OPERATIONS:Mutex<(u64,Option<ChatControl>)>=Mutex::new((0,None));
fn current(ticket:u64)->Result<()>{if OPERATIONS.lock().map_err(|_|"operation lock")?.0!=ticket{return Err("operation cancelled".into());}Ok(())}
struct Registered;
impl Drop for Registered{fn drop(&mut self){if let Ok(mut s)=OPERATIONS.lock(){s.1=None;}}}
fn trusted(id:&Identity,fp:&str,card:&str)->Result<Contact>{
 let peer=Contact::parse(card)?;
 if fp.len()!=64||!fp.eq_ignore_ascii_case(&peer.fingerprint())||peer.fingerprint()==id.fingerprint(){return Err("peer fingerprint mismatch or self contact".into());}
 Ok(peer)
}
fn execute(command:&str)->Result<String>{
 if command.len()>LIMIT{return Err("input too large".into());}
 if command=="epoch"{return Ok(OPERATIONS.lock().map_err(|_|"operation lock")?.0.to_string());}
 if command=="cancel"{let mut s=OPERATIONS.lock().map_err(|_|"operation lock")?;s.0=s.0.checked_add(1).ok_or("operation counter")?;if let Some(c)=s.1.take(){c.cancel();}return Ok("Cancelled".into());}
 if command=="proof"{
  let p=prove_chat()?;
  return Ok(format!("PASS: Rust ØMP local proof\nForward: {}\nReverse: {}\nNew paths: {}\nDuplicates suppressed: {}\nFinished: {}",p.sent,p.received,p.learned,p.duplicates,p.finished));
 }
 let mut state=IDENTITY.try_lock().map_err(|_|"native field test already running")?;
 if state.is_none(){*state=Some(Identity::generate()?);}
 let id=state.as_ref().ok_or("identity unavailable")?;
 if command=="identity"{return Ok(id.fingerprint());}
 if let Some(address)=command.strip_prefix("card\n"){
  let addr:SocketAddr=address.parse()?;
  if addr.ip().is_unspecified()||addr.ip().is_multicast()||addr.port()==0{return Err("explicit unicast endpoint required".into());}
  return Ok(Contact::new(id.public_certificate(),&[addr])?.encode());
 }
 let mut fields=command.splitn(5,'\n');
 let op=fields.next().unwrap_or("");
 let ticket:u64=fields.next().ok_or("missing operation ticket")?.parse()?;current(ticket)?;
 let endpoint=fields.next().ok_or("missing endpoint")?;
 let fp=fields.next().ok_or("missing verified fingerprint")?;
 let peer=trusted(id,fp,fields.next().ok_or("missing peer card")?)?;
 let timeout=Duration::from_secs(3);
 match op{
  "listen"=>{
   let addr:SocketAddr=endpoint.parse()?;
   let listener=TcpListener::bind(addr)?;
   let (receiver,control,_)=ChatReceiver::new(vec![listener])?;
   control.queue(REPLY)?;
   {let mut s=OPERATIONS.lock().map_err(|_|"operation lock")?;if s.0!=ticket{return Err("operation cancelled".into());}s.1=Some(control.clone());}
   let _registration=Registered;
   let r=receiver.receive(id,peer.certificate(),timeout,Duration::from_secs(90))?;
   current(ticket)?;
   if r.received!=[QUERY]||r.outgoing_confirmed!=1||!r.finished{return Err("field test incomplete; no confirmed round trip".into());}
   Ok(format!("PASS: authenticated Rust listener\nForward received: 1\nReverse confirmed: 1\nDuplicates: {}\nClosed: true",r.duplicates))
  }
  "connect"=>{
   if !endpoint.is_empty(){return Err("connector endpoint must be empty".into());}
   let mut c=ChatClient::connect(id,peer.certificate(),peer.addresses(),timeout,HintPolicy::KnownIpOnly)?;
   current(ticket)?;let first=c.step(Some(QUERY),false)?;current(ticket)?;
   if first.received.as_deref()!=Some(REPLY)||first.outgoing_confirmed!=1{return Err("unexpected field reply".into());}
   if !c.step(None,true)?.finished{return Err("close not confirmed".into());}
   current(ticket)?;
   Ok(format!("PASS: authenticated Rust connector\nForward confirmed: 1\nReverse received: 1\nAuthenticated paths: {}\nClosed: true",c.report().delivery.established_paths))
  }
  _=>Err("unsupported native command".into())
 }
}
/// # Safety
/// Caller supplies valid nonoverlapping buffers for this synchronous call.
/// No panic crosses this ABI.
#[no_mangle]
pub unsafe extern "C" fn omid_android_call(input:*const u8,len:usize,out:*mut u8,cap:usize)->i32{
 if input.is_null()||out.is_null()||len==0||len>LIMIT||cap==0||cap>LIMIT{return -1;}
 std::panic::catch_unwind(||{
  let bytes=unsafe{std::slice::from_raw_parts(input,len)};
  let answer=match std::str::from_utf8(bytes){
   Ok(command)=>match execute(command){Ok(s)=>s,Err(_)=>"ERROR: native operation failed; check address, fingerprint and reachability".into()},
   Err(_)=>"ERROR: invalid UTF-8".into()
  };
  if answer.len()>cap{return -1;}
  unsafe{std::ptr::copy_nonoverlapping(answer.as_ptr(),out,answer.len());}
  answer.len() as i32
 }).unwrap_or(-1)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn validates_peer_and_executes_real_core(){
  let fingerprint=execute("identity").unwrap();assert_eq!(fingerprint.len(),64);
  let card=execute("card\n127.0.0.1:9042").unwrap();
  assert_eq!(Contact::parse(&card).unwrap().fingerprint(),fingerprint);
  let ticket=execute("epoch").unwrap();
  assert!(execute(&format!("connect\n{ticket}\n\n{fingerprint}\n{card}")).is_err());
  execute("cancel").unwrap();assert!(current(ticket.parse().unwrap()).is_err());
  assert!(execute("card\n0.0.0.0:0").is_err());
  assert!(execute("proof").unwrap().starts_with("PASS"));
 }
 #[test]fn ffi_rejects_bad_utf8_and_bounds(){
  let mut out=[0u8;256];let input=[255u8];
  let n=unsafe{omid_android_call(input.as_ptr(),1,out.as_mut_ptr(),out.len())};
  assert!(n>0);assert!(std::str::from_utf8(&out[..n as usize]).unwrap().starts_with("ERROR"));
  assert_eq!(unsafe{omid_android_call(std::ptr::null(),1,out.as_mut_ptr(),out.len())},-1);
 }
}
