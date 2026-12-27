// Copyright (c) 2026 SDEV / AIO contributors. Original project: https://github.com/sdev-ch/omid
// SPDX-License-Identifier: AGPL-3.0-only
// Current combined distribution; prior MIT grants remain valid for previously licensed material. See LICENSING.md.

#![forbid(unsafe_code)]
use omid_native::{Identity, MAX_CERTIFICATE, MAX_MESSAGE, receive_one, send, vault, contact::Contact};
use zeroize::Zeroizing;
use std::path::Path;
use std::{io::{self, BufRead, Write}, net::{SocketAddr,TcpListener}, time::Duration};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
fn hex(bytes:&[u8])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
fn line(prompt:&str,max:usize)->Result<String>{
    print!("{prompt}");io::stdout().flush()?;
    let mut value=String::new();
    use std::io::Read;
    let read=io::stdin().lock().take((max+3) as u64).read_line(&mut value)?;
    if read==0||value.trim_end_matches(['\r','\n']).len()>max{return Err("invalid input length".into());}
    Ok(value.trim_end_matches(['\r','\n']).to_owned())
}
fn decode(value:&str)->Result<Vec<u8>>{
    let b=value.as_bytes();
    if b.is_empty()||b.len()%2!=0||b.len()>MAX_CERTIFICATE*2||!b.iter().all(u8::is_ascii_hexdigit){return Err("invalid certificate".into());}
    (0..b.len()).step_by(2).map(|i|u8::from_str_radix(&value[i..i+2],16).map_err(Into::into)).collect()
}
fn password()->Result<Zeroizing<String>>{
 // The preview has no portable no-echo TTY implementation. Do not pretend otherwise.
 // A trusted pipe can supply the first stdin line; interactive entry is visibly echoed.
 use std::io::IsTerminal;
 if io::stdin().is_terminal(){return Err("Interactive passphrase entry disabled until a no-echo provider is integrated. Use a trusted non-logging secret-input pipe.".into());}
 Ok(Zeroizing::new(line("Vault passphrase (12+ bytes): ",1024)?))
}
fn trusted_card(path:&str)->Result<Contact>{
 let card=Contact::load(Path::new(path))?;
 println!("Peer certificate SHA-256: {}",card.fingerprint());
 let verified=line("Enter full peer fingerprint obtained independently: ",64)?;
 if verified.to_ascii_lowercase()!=card.fingerprint(){return Err("peer fingerprint mismatch".into());}
 Ok(card)
}
fn persistent(args:&[String])->Result<bool>{
 let Some(command)=args.first().map(String::as_str) else{return Ok(false)};
 match command{
  "identity-create"|"identity-show"=>{
   if args.len()!=2{return Err("identity-create/show VAULT".into());}
   let pass=password()?;let path=Path::new(&args[1]);
   let id=if command=="identity-create"{vault::create(path,pass.as_bytes())?}else{vault::load(path,pass.as_bytes())?};
   println!("Identity certificate SHA-256: {}",id.fingerprint());
  }
  "card-export"=>{
   if args.len()<4{return Err("card-export VAULT CARD IP:PORT [IP:PORT ...]".into());}
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;
   let paths=args[3..].iter().map(|a|a.parse::<SocketAddr>()).collect::<std::result::Result<Vec<_>,_>>()?;
   Contact::new(id.public_certificate(),&paths)?.save_new(Path::new(&args[2]))?;
   println!("Public contact card saved. Share privately. Certificate SHA-256: {}",id.fingerprint());
  }
  "chat-listen"|"chat-connect"=>{
   use omid_native::continuity::renewal::{HintPolicy,live::chat::{ChatClient,ChatReceiver}};
   use std::sync::mpsc;
   if (command=="chat-listen"&&(args.len()<4||args.len()-3>omid_native::MAX_PATHS))||
      (command=="chat-connect"&&!(args.len()==3||args.len()==4&&args[3]=="--allow-new-ip")){
      return Err("chat-listen VAULT PEER_CARD BIND... | chat-connect VAULT PEER_CARD [--allow-new-ip]".into());
   }
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;drop(pass);
   let peer=trusted_card(&args[2])?;let timeout=Duration::from_secs(3);
   let (tx,rx)=mpsc::sync_channel::<String>(8);
   // The executable owns this stdin reader until process exit. The library
   // does not spawn a console reader. Network processing never blocks on input.
   std::thread::spawn(move||{while let Ok(value)=line("",MAX_MESSAGE){let quit=value=="/quit";if tx.send(value).is_err()||quit{return;}}});
   println!("Ømid direct chat · type a message or /quit. Preview: 120-second receiver window.");
   if command=="chat-listen"{
    let mut listeners=Vec::new();for a in &args[3..]{listeners.push(TcpListener::bind(a.parse::<SocketAddr>()?)?);}
    let (receiver,control,_bindings)=ChatReceiver::new(listeners)?;
    let pin=peer.certificate().to_vec();
    let worker=std::thread::spawn(move||receiver.receive(&id,&pin,timeout,Duration::from_secs(120)));
    let mut cursor=0;let mut confirmed=0;let mut closing=false;
    loop{
      let snap=control.snapshot(cursor)?;
      for body in &snap.received{println!("Peer: {body:?}");}cursor+=snap.received.len();
      if snap.outgoing_confirmed!=confirmed{confirmed=snap.outgoing_confirmed;println!("Peer accepted {confirmed} outgoing messages");}
      if worker.is_finished(){break;}
      if !closing{
        match rx.try_recv(){
          Ok(body) if body=="/quit"=>{control.request_close()?;closing=true;},
          Ok(body) if !body.is_empty()=>{if let Err(e)=control.queue(&body){println!("Not queued: {e}");}},
          Err(mpsc::TryRecvError::Disconnected)=>{control.request_close()?;closing=true;},
          _=>{}
        }
      }
      std::thread::sleep(Duration::from_millis(100));
    }
    let report=worker.join().map_err(|_|"chat receiver panic")??;
    for body in &report.received[cursor..]{println!("Peer: {body:?}");}
    println!("Peer accepted {}/{} queued outgoing messages; session closed: {}",report.outgoing_confirmed,report.outgoing_queued,report.finished);
    if !report.finished{return Err("chat ended without confirmed close".into());}
   }else{
    let policy=if args.len()==4{HintPolicy::PeerAdvertised}else{HintPolicy::KnownIpOnly};
    let mut client=ChatClient::connect(&id,peer.certificate(),peer.addresses(),timeout,policy)?;
    let mut closing=false;let mut confirmed=0;
    loop{
      let body=if closing{None}else{match rx.try_recv(){
        Ok(value) if value=="/quit"=>{closing=true;None},
        Ok(value) if !value.is_empty()=>Some(value),
        Err(mpsc::TryRecvError::Disconnected)=>{closing=true;None},
        _=>None
      }};
      let step=match client.step(body.as_deref(),closing){Ok(s)=>s,Err(e)=>{println!("Delivery state: {:?}",client.report().delivery);return Err(e);}};
      if let Some(body)=step.received{println!("Peer: {body:?}");}
      if step.outgoing_confirmed!=confirmed{confirmed=step.outgoing_confirmed;println!("Peer accepted {confirmed} outgoing messages");}
      if step.finished{break;}
      closing=step.peer_closing;
      if body.is_none(){std::thread::sleep(Duration::from_millis(250));}
    }
   }
  }
  "listen-live"|"send-live"=>{
   use omid_native::continuity::{MAX_SESSION_MESSAGES,renewal::{HintPolicy,live::{LiveReceiver,LiveSender}}};
   if (command=="listen-live"&&(args.len()<4||args.len()-3>omid_native::MAX_PATHS))||
      (command=="send-live"&&!(args.len()==3||args.len()==4&&args[3]=="--allow-new-ip")){
      return Err("listen-live VAULT PEER_CARD BIND... | send-live VAULT PEER_CARD [--allow-new-ip]".into());
   }
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;drop(pass);
   let peer=trusted_card(&args[2])?;let timeout=Duration::from_secs(3);
   if command=="listen-live"{
    let mut listeners=Vec::new();for a in &args[3..]{listeners.push(TcpListener::bind(a.parse::<SocketAddr>()?)?);}
    let (receiver,_control)=LiveReceiver::new(listeners)?;
    println!("Direct live session, 120-second receive window. Explicit listeners may be advertised.");
    let report=receiver.receive(&id,peer.certificate(),timeout,Duration::from_secs(120))?;
    for (n,body) in report.messages.iter().enumerate(){println!("Accepted {}: {body:?}",n+1);}
    println!("Received {}; duplicate frames suppressed {}; finish received {}",report.messages.len(),report.duplicates,report.finished);
    if !report.finished{return Err("session incomplete".into());}
   }else{
    let policy=if args.len()==4{
     println!("Opt-in: bounded attempts to new numeric IPs advertised by this pinned peer.");HintPolicy::PeerAdvertised
    }else{HintPolicy::KnownIpOnly};
    let mut sender=LiveSender::connect(&id,peer.certificate(),peer.addresses(),timeout,policy)?;
    println!("Connected. Enter text to send immediately, blank line to finish.");
    for _ in 0..MAX_SESSION_MESSAGES{
      let body=line("Message: ",MAX_MESSAGE)?;if body.is_empty(){break;}
      if !sender.send(&body)?{println!("Delivery state: {:?}",sender.report().delivery);return Err("session stopped; do not blindly resend".into());}
      println!("Confirmed {}; live paths {}; learned {}; recovered {}",sender.report().delivery.confirmed,sender.active_paths(),sender.report().learned_paths,sender.report().recovered_paths);
    }
    if !sender.finish()?{return Err("finish receipt unknown".into());}
   }
  }
  "listen-renew"|"send-renew"=>{
   use omid_native::continuity::{MAX_SESSION_MESSAGES,renewal::{receive_renewable,send_renewable,HintPolicy}};
   if (command=="listen-renew"&&(args.len()<4||args.len()-3>omid_native::MAX_PATHS))||
      (command=="send-renew"&&!(args.len()==3||args.len()==4&&args[3]=="--allow-new-ip")){
      return Err("listen-renew VAULT PEER_CARD BIND... | send-renew VAULT PEER_CARD [--allow-new-ip]".into());
   }
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;drop(pass);
   let peer=trusted_card(&args[2])?;let timeout=Duration::from_secs(3);
   if command=="listen-renew"{
     let mut listeners=Vec::new();for a in &args[3..]{let addr:SocketAddr=a.parse()?;listeners.push(TcpListener::bind(addr)?);}
     println!("Listening for one renewable session (60 seconds); explicit bound addresses may be shared with the verified peer.");
     let report=receive_renewable(listeners,&id,peer.certificate(),timeout,Duration::from_secs(60))?;
     for (n,body) in report.messages.iter().enumerate(){println!("Accepted {}: {body:?}",n+1);}
     println!("Received {}; duplicate frames suppressed {}; finish received {}",report.messages.len(),report.duplicates,report.finished);
     if !report.finished{return Err("session incomplete; received prefix shown above".into());}
   }else{
     let policy=if args.len()==4{
       println!("Opt-in: the pinned peer may suggest new numeric unicast IPs for limited connection attempts. No message is sent before TLS and session authentication.");
       HintPolicy::PeerAdvertised
     }else{HintPolicy::KnownIpOnly};
     let mut messages=Vec::new();while messages.len()<MAX_SESSION_MESSAGES{let body=line("Message (blank line to send batch): ",MAX_MESSAGE)?;if body.is_empty(){break;}messages.push(body);}
     let r=send_renewable(&id,peer.certificate(),peer.addresses(),&messages,timeout,policy)?;
     println!("Initial paths: {}; advertised: {}; ignored: {}; new authenticated paths: {}",r.initial_paths,r.advertised_paths,r.ignored_hints,r.new_paths);
     println!("Confirmed: {}/{}; failed paths: {}; finish acknowledged: {}",r.delivery.confirmed,messages.len(),r.delivery.failed_paths,r.delivery.finished);
     if let Some(n)=r.delivery.uncertain_sequence{println!("Delivery unknown for message {}; do not automatically resend.",n+1);}
     if !r.delivery.finished{return Err("session incomplete; do not assume delivery".into());}
   }
  }
  "listen-session"|"send-session"=>{
   use omid_native::continuity::{receive_session,send_session,MAX_SESSION_MESSAGES};
   if (command=="listen-session"&&args.len()<4)||(command=="send-session"&&args.len()!=3){return Err("listen-session VAULT PEER_CARD BIND... | send-session VAULT PEER_CARD".into());}
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;drop(pass);
   let peer=trusted_card(&args[2])?;let timeout=Duration::from_secs(3);
   if command=="listen-session"{
    if args.len()-3>omid_native::MAX_PATHS{return Err("too many listeners".into());}
    let mut listeners=Vec::new();for a in &args[3..]{let addr:SocketAddr=a.parse()?;listeners.push(TcpListener::bind(addr)?);}
    println!("Listening directly for one session (60 second window)");
    let report=receive_session(listeners,&id,peer.certificate(),timeout,Duration::from_secs(60))?;
    for (n,body) in report.messages.iter().enumerate(){println!("Accepted {}: {body:?}",n+1);}
    println!("Received {}; duplicate frames suppressed {}; finish received {}",report.messages.len(),report.duplicates,report.finished);
    if !report.finished{return Err("session incomplete; received prefix shown above".into());}
   }else{
    let mut messages=Vec::new();
    while messages.len()<MAX_SESSION_MESSAGES{let body=line("Message (blank line to send batch): ",MAX_MESSAGE)?;if body.is_empty(){break;}messages.push(body);}
    let report=send_session(&id,peer.certificate(),peer.addresses(),&messages,timeout)?;
    println!("Authenticated paths: {}; confirmed: {}/{}; failed paths: {}; finish acknowledged: {}",report.established_paths,report.confirmed,messages.len(),report.failed_paths,report.finished);
    if let Some(n)=report.uncertain_sequence{println!("Delivery unknown for message {}; do not automatically resend.",n+1);}
    if !report.finished{return Err("session incomplete; do not assume delivery".into());}
   }
  }
  "listen-with"|"send-with"=>{
   if args.len()!=if command=="listen-with"{4}else{3}{return Err("listen-with VAULT PEER_CARD BIND | send-with VAULT PEER_CARD".into());}
   let pass=password()?;let id=vault::load(Path::new(&args[1]),pass.as_bytes())?;drop(pass);
   let peer=trusted_card(&args[2])?;let timeout=Duration::from_secs(3);
   if command=="listen-with"{
    let addr:SocketAddr=args[3].parse()?;let listener=TcpListener::bind(addr)?;println!("Listening on {}",listener.local_addr()?);
    let message=receive_one(&listener,&id,peer.certificate(),timeout)?;println!("Accepted: {message:?}");
   }else{
    let message=line("Message: ",MAX_MESSAGE)?;
    let path=send(&id,peer.certificate(),peer.addresses(),&message,timeout)?;println!("Peer acknowledged over {path}");
   }
  }
  _=>return Ok(false)
 }
 Ok(true)
}
fn run()->Result<()>{
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.as_slice()==["--license"]{println!("Ømid / ØMP · AIO · Copyright (c) 2026 SDEV / AIO contributors\nAGPL-3.0-only; legacy MIT rights preserved. No warranty. Corresponding source and license: https://github.com/sdev-ch/omid");return Ok(());}
    if args.as_slice()==["prove-chat"]{let proof=omid_native::continuity::renewal::live::chat::prove_chat()?;println!("Ømid direct chat proof: {proof:?}");return Ok(());}
    if args.as_slice()==["prove-recovery"]{let proof=omid_native::continuity::renewal::live::prove_same_epoch_recovery()?;println!("Ømid same-epoch local proof: {proof:?}");return Ok(());}
    if args.as_slice()==["prove-live"]{let proof=omid_native::continuity::renewal::live::prove_live_growth()?;println!("Ømid local controlled proof: {proof:?}");return Ok(());}
    if persistent(&args)?{return Ok(());}
    if args.len()<2||!matches!(args[0].as_str(),"listen"|"send"){return Err("Usage: omid-native identity-create VAULT | identity-show VAULT | card-export VAULT CARD IP:PORT... | --license | prove-live | prove-recovery | prove-chat | chat-listen VAULT PEER_CARD BIND... | chat-connect VAULT PEER_CARD [--allow-new-ip] | listen-live VAULT PEER_CARD BIND... | send-live VAULT PEER_CARD [--allow-new-ip] | listen-renew VAULT PEER_CARD BIND... | send-renew VAULT PEER_CARD [--allow-new-ip] | listen-session VAULT PEER_CARD BIND... | send-session VAULT PEER_CARD | listen-with VAULT PEER_CARD BIND | send-with VAULT PEER_CARD | listen IP:PORT | send IP:PORT...".into());}
    let identity=Identity::generate()?;
    let listener=if args[0]=="listen"{
      if args.len()!=2{return Err("listen requires one numeric address".into());}
      let addr:SocketAddr=args[1].parse()?;let socket=TcpListener::bind(addr)?;
      println!("Listening on {}",socket.local_addr()?);Some(socket)
    }else{None};
    println!("Ømid native 0.1.0 — development preview. Exchange public certificates privately through an independently authenticated channel. No automatic identity discovery.");
    println!("Public certificate: {}",hex(identity.public_certificate()));
    let peer=decode(&line("Trusted peer certificate (hex): ",MAX_CERTIFICATE*2)?)?;
    let timeout=Duration::from_secs(3);
    if let Some(listener)=listener{
        let message=receive_one(&listener,&identity,&peer,timeout)?;
        // Debug escaping avoids executing terminal escape sequences from an untrusted peer.
        println!("Accepted: {message:?}");
    }else{
        let paths=args[1..].iter().map(|a|a.parse::<SocketAddr>()).collect::<std::result::Result<Vec<_>,_>>()?;
        let message=line("Message: ",MAX_MESSAGE)?;
        let path=send(&identity,&peer,&paths,&message,timeout)?;
        println!("Peer acknowledged over {path}");
    }
    Ok(())
}
fn main(){if let Err(error)=run(){eprintln!("Ømid: {error}");std::process::exit(1);}}
