// Copyright (c) 2026 SDEV / AIO contributors. Original project: https://github.com/sdev-ch/omid
// SPDX-License-Identifier: AGPL-3.0-only
// Current combined distribution; prior MIT grants remain valid for previously licensed material. See LICENSING.md.

//! Live path growth over direct, mutually authenticated connections.
//! v3 carries a bounded address snapshot in DATA receipts, not a directory.
use super::*;
pub mod chat;
use std::collections::HashSet;
const LIVE_ALPN:&[u8]=b"omid-continuity/3";
const MAX_NEW_ATTEMPTS:usize=8;

#[derive(Default)]
struct Bindings{
    addresses:Vec<SocketAddr>,
    pending:Vec<TcpListener>,
    closed:bool,
}
/// Local platform/UI adapter can bind a new listener while a session is active.
/// It is deliberately not callable by the remote peer.
#[derive(Clone)]
pub struct ListenerControl{state:Arc<Mutex<Bindings>>}
impl ListenerControl{
    pub fn add(&self,listener:TcpListener)->Result<SocketAddr>{
        let addr=listener.local_addr()?;
        if !hint_valid(addr){return Err(invalid("explicit permitted listener address required").into());}
        listener.set_nonblocking(true)?;
        let mut state=self.state.lock().map_err(|_|invalid("listener registry lock"))?;
        if state.closed||state.addresses.len()>=MAX_PATHS||state.addresses.contains(&addr){
            return Err(invalid("listener registry closed, full or duplicate").into());
        }
        state.addresses.push(addr);state.pending.push(listener);Ok(addr)
    }
}
/// A one-shot, local receiver instance. Only this owner can run the ledger.
/// Dropping the owner closes the control and releases queued sockets.
pub struct LiveReceiver{state:Arc<Mutex<Bindings>>}
impl LiveReceiver{
    pub fn new(initial:Vec<TcpListener>)->Result<(Self,ListenerControl)>{
        if initial.is_empty()||initial.len()>MAX_PATHS{return Err(invalid("invalid initial listeners").into());}
        let state=Arc::new(Mutex::new(Bindings::default()));
        let owner=Self{state:state.clone()};let control=ListenerControl{state};
        for listener in initial{control.add(listener)?;}
        Ok((owner,control))
    }
    pub fn receive(self,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration)->Result<ReceiveReport>{
        self.receive_inner(identity,peer,path_timeout,lifetime,|_,_|true)
    }
    fn receive_inner(self,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration,
        after_commit:impl Fn(SocketAddr,&Frame)->bool+Sync)->Result<ReceiveReport>{
        check_timeout(path_timeout)?;
        if lifetime.is_zero()||lifetime>MAX_LIFETIME{return Err(invalid("invalid live lifetime").into());}
        let mut config=server_config(identity,peer)?;
        Arc::get_mut(&mut config).ok_or_else(||invalid("configuration already shared"))?.alpn_protocols=vec![LIVE_ALPN.to_vec()];
        let ledger=Mutex::new(Ledger::default());
        // Initial paths come only from the verified card. Hints are returned
        // only after application data is accepted.
        let join=ServerJoin{token:random_token()?,hints:Vec::new()};
        let until=Instant::now()+lifetime;
        let result=thread::scope(|scope|->Result<()>{
            while Instant::now()<until{
                if ledger.lock().map_err(|_|invalid("ledger lock"))?.finished{break;}
                let pending={
                    let mut state=self.state.lock().map_err(|_|invalid("listener registry lock"))?;
                    std::mem::take(&mut state.pending)
                };
                for listener in pending{
                    let config=config.clone();let ledger=&ledger;let join=&join;
                    let state=&self.state;let after_commit=&after_commit;
                    scope.spawn(move||{
                        let Ok(address)=listener.local_addr() else{return;};
                        let mut attempts=0;
                        while Instant::now()<until&&attempts<MAX_ATTEMPTS_PER_LISTENER{
                            if ledger.lock().map(|l|l.finished).unwrap_or(true){break;}
                            match listener.accept(){
                                Ok((socket,_))=>{
                                    attempts+=1;
                                    let _=serve(socket,address,config.clone(),peer,ledger,join,state,until,path_timeout,after_commit);
                                }
                                Err(e) if e.kind()==io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(10)),
                                Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                                Err(_)=>break,
                            }
                        }
                    });
                }
                thread::sleep(Duration::from_millis(10));
            }
            // Reject further additions before joining existing workers.
            let mut state=self.state.lock().map_err(|_|invalid("listener registry lock"))?;
            state.closed=true;state.pending.clear();Ok(())
        });
        result?;
        let ledger=ledger.into_inner().map_err(|_|invalid("ledger lock"))?;
        Ok(ReceiveReport{messages:ledger.messages,finished:ledger.finished,duplicates:ledger.duplicates})
    }
}
impl Drop for LiveReceiver{
    fn drop(&mut self){if let Ok(mut state)=self.state.lock(){state.closed=true;state.pending.clear();}}
}
fn serve(socket:TcpStream,address:SocketAddr,config:Arc<ServerConfig>,peer:&[u8],ledger:&Mutex<Ledger>,
    join:&ServerJoin,state:&Mutex<Bindings>,until:Instant,timeout:Duration,after_commit:&impl Fn(SocketAddr,&Frame)->bool)->Result<()>{
    socket.set_nonblocking(false)?;socket.set_nodelay(true)?;
    let mut socket=DeadlineSocket{socket,until:until.min(Instant::now()+timeout)};
    let mut conn=ServerConnection::new(config)?;
    while conn.is_handshaking(){conn.complete_io(&mut socket)?;}
    verify_peer_protocol(conn.peer_certificates(),conn.alpn_protocol(),peer,LIVE_ALPN)?;
    let mut stream=StreamOwned::new(conn,socket);
    stream.sock.until=until.min(Instant::now()+timeout);
    join.accept(&mut stream,ledger)?;
    loop{
        stream.sock.until=until;
        let frame=read_frame(&mut stream)?;
        ledger.lock().map_err(|_|invalid("ledger lock"))?.apply(&frame)?;
        if !after_commit(address,&frame){return Err(invalid("injected receipt loss").into());}
        stream.sock.until=until.min(Instant::now()+timeout);
        stream.write_all(&receipt(&frame))?;
        if frame.kind==DATA{
            let hints=state.lock().map_err(|_|invalid("listener registry lock"))?.addresses.clone();
            write_hello(&mut stream,&Hello{session:frame.session,token:join.token,hints})?;
        }else{stream.flush()?;return Ok(());}
    }
}
fn transact_live(stream:&mut ClientStream,frame:&Frame,token:Token,timeout:Duration)->io::Result<Vec<SocketAddr>>{
    stream.sock.until=Instant::now()+timeout;
    write_frame(stream,frame)?;
    let mut got=[0;25];stream.read_exact(&mut got)?;
    if got!=receipt(frame){return Err(invalid("receipt mismatch"));}
    if frame.kind==FINISH{return Ok(Vec::new());}
    let hello=read_hello(stream)?;
    if hello.session!=frame.session||hello.token!=token{return Err(invalid("receipt snapshot session mismatch"));}
    Ok(hello.hints)
}

#[derive(Debug)]
pub struct LiveReport{
    pub delivery:SendReport,
    pub initial_paths:usize,
    pub learned_paths:usize,
    pub new_attempts:usize,
    pub peak_paths:usize,
    pub recovery_attempts:usize,
    pub recovered_paths:usize,
}
/// Stateful sender, usable one message at a time. One logical session; only
/// existing authenticated paths and bounded, in-band advertised additions.
pub struct LiveSender<'a>{
    identity:&'a Identity,peer:&'a [u8],initial:Vec<SocketAddr>,policy:HintPolicy,
    session:SessionId,token:Token,timeout:Duration,paths:Vec<Path>,protocol:&'static [u8],
    attempted:HashSet<SocketAddr>,verified:Vec<SocketAddr>,recovery_attempted:HashSet<SocketAddr>,stopped:bool,report:LiveReport,
}
impl<'a> LiveSender<'a>{
    pub fn connect(identity:&'a Identity,peer:&'a [u8],initial:&[SocketAddr],timeout:Duration,policy:HintPolicy)->Result<Self>{
        Self::connect_protocol(identity,peer,initial,timeout,policy,LIVE_ALPN)
    }
    fn connect_protocol(identity:&'a Identity,peer:&'a [u8],initial:&[SocketAddr],timeout:Duration,policy:HintPolicy,protocol:&'static [u8])->Result<Self>{
        check_timeout(timeout)?;
        let initial=candidates(initial)?;
        let attempted=initial.iter().copied().collect();
        let mut session=[0;16];SystemRandom::new().fill(&mut session).map_err(|_|invalid("session random"))?;
        let mut paths=connect_paths(identity,peer,&initial,timeout,protocol)?;
        if paths.is_empty(){return Err(io::Error::new(io::ErrorKind::NotConnected,"no authenticated direct path").into());}
        let mut first=paths.remove(0);
        let hello=client_join(&mut first,session,None,Instant::now()+timeout)?;
        if !hello.hints.is_empty(){return Err(invalid("v3 bootstrap must not contain hints").into());}
        let mut paths=attach_paths(paths,session,hello.token,timeout);
        paths.push(first);let count=paths.len();
        let verified=paths.iter().map(|p|p.address).collect();
        Ok(Self{identity,peer,initial,policy,session,token:hello.token,timeout,paths,protocol,attempted,verified,recovery_attempted:HashSet::new(),stopped:false,
            report:LiveReport{initial_paths:count,learned_paths:0,new_attempts:0,peak_paths:count,recovery_attempts:0,recovered_paths:0,
            delivery:SendReport{established_paths:count,confirmed:0,uncertain_sequence:None,finished:false,failed_paths:0,used_paths:Vec::new()}}})
    }
    pub fn report(&self)->&LiveReport{&self.report}
    pub fn active_paths(&self)->usize{self.paths.len()}
    fn expand(&mut self,hints:Vec<SocketAddr>){
        let mut extra=Vec::new();
        for hint in hints{
            if self.paths.len()+extra.len()>=MAX_PATHS||self.report.new_attempts>=MAX_NEW_ATTEMPTS{break;}
            if self.attempted.contains(&hint)||!hint_allowed(hint,&self.initial,self.policy){continue;}
            self.attempted.insert(hint);self.report.new_attempts+=1;extra.push(hint);
        }
        if extra.is_empty(){return;}
        // An expansion failure is not a delivery failure: the preceding DATA
        // was already acknowledged. Do not erase that confirmation.
        if let Ok(dialed)=connect_paths(self.identity,self.peer,&extra,self.timeout,self.protocol){
            let new=attach_paths(dialed,self.session,self.token,self.timeout);
            self.report.learned_paths+=new.len();self.report.delivery.established_paths+=new.len();
            for path in &new{if !self.verified.contains(&path.address){self.verified.push(path.address);}}
            self.paths.extend(new);self.report.peak_paths=self.report.peak_paths.max(self.paths.len());
        }
    }
    // Only previously attached endpoints; never create a new recipient ledger.
    fn recover_paths(&mut self){
        if !self.paths.is_empty(){return;}
        let mut targets=Vec::new();
        for &address in &self.verified{
            if self.report.recovery_attempts>=MAX_PATHS{break;}
            if self.recovery_attempted.insert(address){
                targets.push(address);self.report.recovery_attempts+=1;
            }
        }
        if targets.is_empty(){return;}
        if let Ok(dialed)=connect_paths(self.identity,self.peer,&targets,self.timeout,self.protocol){
            let restored=attach_paths(dialed,self.session,self.token,self.timeout);
            self.report.recovered_paths+=restored.len();
            self.report.delivery.established_paths+=restored.len();
            self.paths=restored;
            self.report.peak_paths=self.report.peak_paths.max(self.paths.len());
        }
    }
    /// True means the receiver acknowledged its in-memory commit. False means
    /// stopped; consult uncertain_sequence rather than blindly resending.
    pub fn send(&mut self,body:&str)->Result<bool>{
        if self.stopped{return Err(invalid("session stopped").into());}
        if body.is_empty()||body.len()>MAX_MESSAGE||self.report.delivery.confirmed>=MAX_SESSION_MESSAGES{return Err(invalid("message size or session limit").into());}
        if self.paths.is_empty(){self.stopped=true;return Ok(false);}
        let n=self.report.delivery.confirmed;
        let frame=Frame{kind:DATA,session:self.session,seq:n as u32,body:body.into()};
        let token=self.token;
        let mut hints=deliver_with(&mut self.paths,self.timeout,&mut self.report.delivery,|stream,budget|transact_live(stream,&frame,token,budget));
        if hints.is_none()&&self.paths.is_empty(){
            self.recover_paths();
            if !self.paths.is_empty(){hints=deliver_with(&mut self.paths,self.timeout,&mut self.report.delivery,|stream,budget|transact_live(stream,&frame,token,budget));}
        }
        if let Some(hints)=hints{
            self.report.delivery.confirmed+=1;
            self.expand(hints);Ok(true)
        }else{
            self.report.delivery.uncertain_sequence=Some(n);self.stopped=true;self.paths.clear();Ok(false)
        }
    }
    pub fn finish(&mut self)->Result<bool>{
        if self.stopped||self.report.delivery.confirmed==0{return Err(invalid("cannot finish stopped or empty session").into());}
        let frame=Frame{kind:FINISH,session:self.session,seq:self.report.delivery.confirmed as u32,body:String::new()};
        let token=self.token;
        self.report.delivery.finished=deliver_with(&mut self.paths,self.timeout,&mut self.report.delivery,|stream,budget|transact_live(stream,&frame,token,budget)).is_some();
        self.stopped=true;self.paths.clear();Ok(self.report.delivery.finished)
    }
}

/// Runnable controlled loopback proof. A second listener is actually bound
/// after the first message is confirmed, and the original socket loses an ACK
/// after a subsequent commit. No service or external network is contacted.
#[derive(Debug)]
pub struct ProofReport{pub initial:usize,pub learned:usize,pub confirmed:usize,pub failed_paths:usize,pub duplicates:usize,pub unique:usize,pub finished:bool}
pub fn prove_live_growth()->Result<ProofReport>{
    let alice=Identity::generate()?;let bob=Identity::generate()?;
    let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
    let first=TcpListener::bind("127.0.0.1:0")?;let address=first.local_addr()?;
    let (receiver,control)=LiveReceiver::new(vec![first])?;
    let timeout=Duration::from_secs(3);
    let server=thread::spawn(move||receiver.receive_inner(&bob,&a_pin,timeout,Duration::from_secs(12),|path,frame|{
        !(path==address&&frame.kind==DATA&&frame.seq==2)
    }));
    let outcome=(||->Result<LiveReport>{
        let mut sender=LiveSender::connect(&alice,&b_pin,&[address],timeout,HintPolicy::KnownIpOnly)?;
        if !sender.send("first confirmed")?||sender.active_paths()!=1||sender.report().learned_paths!=0{
            return Err(invalid("initial proof failed").into());
        }
        // Bind only now; the address was not present during bootstrap or the
        // first DATA receipt. The next receipt carries the new bound endpoint.
        let learned=control.add(TcpListener::bind("127.0.0.1:0")?)?;
        if !sender.send("learned during session")?||sender.active_paths()!=2||sender.report().learned_paths!=1{
            return Err(invalid("live expansion proof failed").into());
        }
        // Select the original path for deterministic fault injection; production
        // selection is the measured score. It must fail after memory commit.
        for path in &mut sender.paths{path.score=if path.address==address{Duration::ZERO}else{Duration::from_secs(1)};}
        if !sender.send("receipt lost on initial path")?||!sender.send("continued on new path")?||!sender.finish()?{
            return Err(invalid("continuity proof failed").into());
        }
        if sender.report.delivery.failed_paths!=1||!sender.report.delivery.used_paths.contains(&learned){
            return Err(invalid("learned path not used").into());
        }
        Ok(sender.report)
    })();
    let received=server.join().map_err(|_|invalid("proof receiver panic"))??;
    let sent=outcome?;
    let expected=["first confirmed","learned during session","receipt lost on initial path","continued on new path"];
    if received.messages.iter().map(String::as_str).ne(expected)||received.duplicates!=1||!received.finished||sent.delivery.confirmed!=4{
        return Err(invalid("proof receiver ledger mismatch").into());
    }
    Ok(ProofReport{initial:sent.initial_paths,learned:sent.learned_paths,confirmed:sent.delivery.confirmed,
        failed_paths:sent.delivery.failed_paths,duplicates:received.duplicates,unique:received.messages.len(),finished:received.finished&&sent.delivery.finished})
}

/// Controlled proof: replacement socket joins the same live receiver ledger.
#[derive(Debug)]
pub struct RecoveryProof{
    pub initial:usize,pub recovered:usize,pub recovery_attempts:usize,
    pub confirmed:usize,pub duplicates:usize,pub unique:usize,pub finished:bool,
}
pub fn prove_same_epoch_recovery()->Result<RecoveryProof>{
    use std::sync::atomic::{AtomicBool,Ordering};
    let alice=Identity::generate()?;let bob=Identity::generate()?;
    let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
    let listener=TcpListener::bind("127.0.0.1:0")?;let addr=listener.local_addr()?;
    let (receiver,_control)=LiveReceiver::new(vec![listener])?;
    let timeout=Duration::from_secs(2);
    let server=thread::spawn(move||{
        let lost=AtomicBool::new(false);
        receiver.receive_inner(&bob,&a_pin,timeout,Duration::from_secs(12),|_,frame|{
            !(frame.kind==DATA&&frame.seq==0&&!lost.swap(true,Ordering::SeqCst))
        })
    });
    let outcome=(||->Result<LiveReport>{
        let mut sender=LiveSender::connect(&alice,&b_pin,&[addr],timeout,HintPolicy::KnownIpOnly)?;
        if !sender.send("recover same session")?||!sender.send("continued")?||!sender.finish()?{
            return Err(invalid("recovery proof incomplete").into());
        }
        Ok(sender.report)
    })();
    let received=server.join().map_err(|_|invalid("proof receiver panic"))??;
    let sent=outcome?;
    if sent.initial_paths!=1||sent.recovered_paths!=1||sent.recovery_attempts!=1||
       sent.delivery.failed_paths!=1||sent.delivery.confirmed!=2||sent.delivery.uncertain_sequence.is_some()||
       received.messages.iter().map(String::as_str).ne(["recover same session","continued"])||
       received.duplicates!=1||!received.finished||!sent.delivery.finished{
        return Err(invalid("same-epoch recovery proof mismatch").into());
    }
    Ok(RecoveryProof{initial:sent.initial_paths,recovered:sent.recovered_paths,recovery_attempts:sent.recovery_attempts,
        confirmed:sent.delivery.confirmed,duplicates:received.duplicates,unique:received.messages.len(),finished:true})
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn all_sockets_lost_reattach_same_epoch_without_duplicate(){
        let p=prove_same_epoch_recovery().unwrap();
        assert_eq!((p.initial,p.recovered,p.recovery_attempts,p.confirmed,p.duplicates,p.unique),(1,1,1,2,1,2));
        assert!(p.finished);
    }
    #[test]
    fn learns_a_listener_bound_after_first_confirmed_message(){
        let p=prove_live_growth().unwrap();
        assert_eq!((p.initial,p.learned,p.confirmed,p.failed_paths,p.duplicates,p.unique),(1,1,4,1,1,4));
        assert!(p.finished);
    }
    #[test]
    fn registry_is_bounded_and_closes_with_owner(){
        let initial=TcpListener::bind("127.0.0.1:0").unwrap();
        let duplicate=initial.try_clone().unwrap();
        let (owner,control)=LiveReceiver::new(vec![initial]).unwrap();
        assert!(control.add(duplicate).is_err());
        assert!(control.add(TcpListener::bind("0.0.0.0:0").unwrap()).is_err());
        for _ in 1..MAX_PATHS{control.add(TcpListener::bind("127.0.0.1:0").unwrap()).unwrap();}
        assert!(control.add(TcpListener::bind("127.0.0.1:0").unwrap()).is_err());
        drop(owner);
        assert!(control.add(TcpListener::bind("127.0.0.1:0").unwrap()).is_err());
    }
    #[test]
    fn live_sender_stops_on_ambiguous_delivery(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
        let (receiver,_control)=LiveReceiver::new(vec![listener]).unwrap();
        let timeout=Duration::from_secs(2);
        let server=thread::spawn(move||receiver.receive_inner(&bob,&a_pin,timeout,Duration::from_secs(3),|_,_|false));
        let mut sender=LiveSender::connect(&alice,&b_pin,&[addr],timeout,HintPolicy::KnownIpOnly).unwrap();
        assert!(!sender.send("unknown receipt").unwrap());assert_eq!(sender.report().delivery.confirmed,0);
        assert_eq!(sender.report().delivery.uncertain_sequence,Some(0));
        assert!(sender.send("must not resend").is_err());assert!(sender.finish().is_err());
        assert_eq!(sender.report().recovery_attempts,1);
        let received=server.join().unwrap().unwrap();assert_eq!(received.messages,vec!["unknown receipt"]);assert!(!received.finished);
    }
}
