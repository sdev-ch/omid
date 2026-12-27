// Copyright (c) 2026 SDEV / AIO contributors. Original project: https://github.com/sdev-ch/omid
// SPDX-License-Identifier: AGPL-3.0-only
//! Bidirectional application exchange using a single reachable peer.
//! Client-driven bounded polling avoids simultaneous reads/writes on TLS.
//! It is not a full-duplex transport or an external messaging service.
use super::*;
use std::sync::atomic::{AtomicBool,AtomicU64,Ordering};

const CHAT_ALPN:&[u8]=b"omid-chat/1";
const POLL:u8=0;
const CLOSE:u8=2;

#[derive(Debug,Clone,PartialEq,Eq)]
struct Request{kind:u8,session:SessionId,seq:u32,ack:u32,body:String}
fn request_valid(q:&Request)->io::Result<()>{
    if q.seq as usize>MAX_SESSION_MESSAGES||q.ack as usize>MAX_SESSION_MESSAGES||
       !matches!(q.kind,POLL|DATA|CLOSE)||q.session==[0;16]||
       (q.kind==DATA&&(q.body.is_empty()||q.body.len()>MAX_MESSAGE||q.seq as usize==MAX_SESSION_MESSAGES))||
       (q.kind!=DATA&&!q.body.is_empty()){return Err(invalid("chat request bounds"));}
    Ok(())
}
fn write_request(w:&mut impl Write,q:&Request)->io::Result<()>{
    request_valid(q)?;w.write_all(b"OMQ1")?;w.write_all(&[q.kind])?;
    w.write_all(&q.session)?;w.write_all(&q.seq.to_be_bytes())?;w.write_all(&q.ack.to_be_bytes())?;
    w.write_all(&(q.body.len() as u32).to_be_bytes())?;w.write_all(q.body.as_bytes())?;w.flush()
}
fn read_body(r:&mut impl Read,len:usize)->io::Result<String>{
    if len>MAX_MESSAGE{return Err(invalid("chat body bounds"));}
    let mut b=vec![0;len];r.read_exact(&mut b)?;String::from_utf8(b).map_err(|_|invalid("chat UTF-8"))
}
fn read_request(r:&mut impl Read)->io::Result<Request>{
    let mut h=[0;33];r.read_exact(&mut h)?;
    if &h[..4]!=b"OMQ1"{return Err(invalid("chat request magic"));}
    let q=Request{kind:h[4],session:h[5..21].try_into().unwrap(),seq:u32::from_be_bytes(h[21..25].try_into().unwrap()),
        ack:u32::from_be_bytes(h[25..29].try_into().unwrap()),body:read_body(r,u32::from_be_bytes(h[29..33].try_into().unwrap()) as usize)?};
    request_valid(&q)?;Ok(q)
}
#[derive(Debug,Clone,PartialEq,Eq)]
struct Response{closing:bool,finished:bool,body:String}
fn write_response(w:&mut impl Write,q:&Request,r:&Response)->io::Result<()>{
    if r.body.len()>MAX_MESSAGE||r.finished&&(!r.closing||!r.body.is_empty()||q.kind!=CLOSE){return Err(invalid("chat response bounds"));}
    w.write_all(b"OMS1")?;w.write_all(&q.session)?;w.write_all(&[q.kind])?;
    w.write_all(&q.seq.to_be_bytes())?;w.write_all(&q.ack.to_be_bytes())?;
    w.write_all(&(q.seq+u32::from(q.kind==DATA)).to_be_bytes())?;
    w.write_all(&[u8::from(r.closing)|u8::from(r.finished)<<1])?;
    w.write_all(&(r.body.len() as u32).to_be_bytes())?;w.write_all(r.body.as_bytes())?;w.flush()
}
fn read_response(r:&mut impl Read,q:&Request)->io::Result<Response>{
    let mut h=[0;38];r.read_exact(&mut h)?;
    if &h[..4]!=b"OMS1"||h[4..20]!=q.session||h[20]!=q.kind||
       u32::from_be_bytes(h[21..25].try_into().unwrap())!=q.seq||
       u32::from_be_bytes(h[25..29].try_into().unwrap())!=q.ack||
       u32::from_be_bytes(h[29..33].try_into().unwrap())!=q.seq+u32::from(q.kind==DATA)||h[33]>3{
        return Err(invalid("chat response does not match request"));
    }
    let response=Response{closing:h[33]&1!=0,finished:h[33]&2!=0,
        body:read_body(r,u32::from_be_bytes(h[34..38].try_into().unwrap()) as usize)?};
    if response.finished&&(!response.closing||!response.body.is_empty()||q.kind!=CLOSE)||
       !response.body.is_empty()&&q.ack as usize>=MAX_SESSION_MESSAGES{
        return Err(invalid("chat response state"));
    }
    Ok(response)
}

#[derive(Default)]
struct Outbound{messages:Vec<String>,offered:usize,confirmed:usize,closing:bool,closed:bool}
#[derive(Default)]
struct Shared{inbound:Mutex<Ledger>,outbound:Mutex<Outbound>,cancelled:AtomicBool,next_socket:AtomicU64,sockets:Mutex<Vec<u64>>}
struct SocketGuard<'a>{shared:&'a Shared,id:u64}
impl Drop for SocketGuard<'_>{fn drop(&mut self){if let Ok(mut sockets)=self.shared.sockets.lock(){sockets.retain(|id|*id!=self.id);}}}
impl Shared{
 fn register(&self)->io::Result<SocketGuard<'_>>{
  let mut sockets=self.sockets.lock().map_err(|_|invalid("socket registry lock"))?;
  if self.cancelled.load(Ordering::Acquire)||sockets.len()>=MAX_PATHS*4{return Err(invalid("chat cancelled or busy"));}
  let id=self.next_socket.fetch_add(1,Ordering::Relaxed);sockets.push(id);Ok(SocketGuard{shared:self,id})
 }
 fn cancel(&self){self.cancelled.store(true,Ordering::Release);}
}
impl Shared{
    fn process(&self,q:&Request)->io::Result<Response>{
        request_valid(q)?;
        // All operations needing both locks acquire inbound first.
        let mut ledger=self.inbound.lock().map_err(|_|invalid("inbound lock"))?;
        let mut out=self.outbound.lock().map_err(|_|invalid("outbound lock"))?;
        let ack=q.ack as usize;
        if self.cancelled.load(Ordering::Acquire)||ledger.session!=Some(q.session)||ledger.finished||ack<out.confirmed||ack>out.offered{
            return Err(invalid("chat session or reverse acknowledgment"));
        }
        if q.kind==DATA{
            ledger.apply(&Frame{kind:DATA,session:q.session,seq:q.seq,body:q.body.clone()})?;
        }else if q.seq as usize!=ledger.messages.len(){return Err(invalid("chat cursor mismatch"));}
        out.confirmed=ack;
        if q.kind==CLOSE{out.closing=true;}
        let body=out.messages.get(ack).cloned().unwrap_or_default();
        if !body.is_empty(){out.offered=out.offered.max(ack+1);}
        let finished=q.kind==CLOSE&&ack==out.messages.len();
        if finished{ledger.finished=true;out.closed=true;}
        Ok(Response{closing:out.closing,finished,body})
    }
}

/// Local controls: queue messages independently of remote DATA, inspect
/// committed incoming messages and request orderly closure. Nothing is stored
/// remotely or on disk. Each direction is limited to 256 messages.
#[derive(Clone)]
pub struct ChatControl{shared:Arc<Shared>}
#[derive(Debug)]
pub struct ChatSnapshot{
    pub received:Vec<String>,pub outgoing_queued:usize,pub outgoing_confirmed:usize,
    pub duplicates:usize,pub closing:bool,pub finished:bool,
}
impl ChatControl{
    pub fn queue(&self,body:&str)->Result<usize>{
        if body.is_empty()||body.len()>MAX_MESSAGE{return Err(invalid("chat message size").into());}
        let mut state=self.shared.outbound.lock().map_err(|_|invalid("outbound lock"))?;
        if self.shared.cancelled.load(Ordering::Acquire)||state.closing||state.closed||state.messages.len()>=MAX_SESSION_MESSAGES{return Err(invalid("chat queue closed or full").into());}
        let n=state.messages.len();state.messages.push(body.into());Ok(n)
    }
    /// Abort the local receive operation, including blocked socket I/O.
    pub fn cancel(&self){self.shared.cancel();}
    pub fn request_close(&self)->Result<()>{
        self.shared.outbound.lock().map_err(|_|invalid("outbound lock"))?.closing=true;Ok(())
    }
    pub fn snapshot(&self,from:usize)->Result<ChatSnapshot>{
        let ledger=self.shared.inbound.lock().map_err(|_|invalid("inbound lock"))?;
        let out=self.shared.outbound.lock().map_err(|_|invalid("outbound lock"))?;
        if from>ledger.messages.len(){return Err(invalid("chat event cursor").into());}
        Ok(ChatSnapshot{received:ledger.messages[from..].to_vec(),outgoing_queued:out.messages.len(),outgoing_confirmed:out.confirmed,
            duplicates:ledger.duplicates,closing:out.closing,finished:ledger.finished})
    }
}

pub struct ChatReceiver{receiver:LiveReceiver,shared:Arc<Shared>}
impl ChatReceiver{
    pub fn new(listeners:Vec<TcpListener>)->Result<(Self,ChatControl,ListenerControl)>{
        let (receiver,bindings)=LiveReceiver::new(listeners)?;
        let shared=Arc::new(Shared::default());let control=ChatControl{shared:shared.clone()};
        Ok((Self{receiver,shared},control,bindings))
    }
    pub fn receive(self,identity:&Identity,peer:&[u8],timeout:Duration,lifetime:Duration)->Result<ChatSnapshot>{
        self.receive_inner(identity,peer,timeout,lifetime,|_,_|true)
    }
    fn receive_inner(self,identity:&Identity,peer:&[u8],timeout:Duration,lifetime:Duration,
        after_commit:impl Fn(SocketAddr,&Request)->bool+Sync)->Result<ChatSnapshot>{
        check_timeout(timeout)?;
        if lifetime.is_zero()||lifetime>MAX_LIFETIME{return Err(invalid("chat lifetime").into());}
        let mut config=server_config(identity,peer)?;
        Arc::get_mut(&mut config).ok_or_else(||invalid("configuration already shared"))?.alpn_protocols=vec![CHAT_ALPN.to_vec()];
        let join=ServerJoin{token:random_token()?,hints:Vec::new()};
        let until=Instant::now()+lifetime;
        let shared=&self.shared;let bindings=&self.receiver.state;
        thread::scope(|scope|->Result<()>{
            while Instant::now()<until&&!shared.cancelled.load(Ordering::Acquire){
                if shared.inbound.lock().map_err(|_|invalid("inbound lock"))?.finished{break;}
                let pending={let mut b=bindings.lock().map_err(|_|invalid("bindings lock"))?;std::mem::take(&mut b.pending)};
                for listener in pending{
                    let config=config.clone();let join=&join;let after_commit=&after_commit;
                    scope.spawn(move||{
                        let Ok(address)=listener.local_addr() else{return;};
                        // Bounded parallel handshake slots: one stalled connection cannot
                        // monopolize a listener. Total rate is deliberately bounded.
                        thread::scope(|workers|{
                            let mut active:Vec<std::thread::ScopedJoinHandle<'_,()>>=Vec::new();
                            let mut attempts=0;
                            while Instant::now()<until&&!shared.cancelled.load(Ordering::Acquire)&&attempts<64{
                                if shared.inbound.lock().map(|l|l.finished).unwrap_or(true){break;}
                                let mut i=0;while i<active.len(){if active[i].is_finished(){let _=active.swap_remove(i).join();}else{i+=1;}}
                                if active.len()>=4{thread::sleep(Duration::from_millis(10));continue;}
                                match listener.accept(){
                                    Ok((socket,_))=>{
                                        attempts+=1;let config=config.clone();
                                        active.push(workers.spawn(move||{let _=serve_chat(socket,address,config,peer,shared,join,bindings,until,timeout,after_commit);}));
                                        thread::sleep(Duration::from_millis(25));
                                    }
                                    Err(e) if e.kind()==io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(10)),
                                    Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                                    Err(_)=>break,
                                }
                            }
                        });
                    });
                }
                thread::sleep(Duration::from_millis(10));
            }
            let mut b=bindings.lock().map_err(|_|invalid("bindings lock"))?;b.closed=true;b.pending.clear();Ok(())
        })?;
        self.shared.outbound.lock().map_err(|_|invalid("outbound lock"))?.closed=true;
        ChatControl{shared:self.shared.clone()}.snapshot(0)
    }
}
impl Drop for ChatReceiver{
    fn drop(&mut self){if let Ok(mut out)=self.shared.outbound.lock(){out.closed=true;}}
}
// Short blocking I/O slices preserve the absolute deadline and TLS byte stream,
// while cancellation no longer depends on OS-specific cross-thread shutdown.
struct CancelSocket<'a>{socket:TcpStream,until:Instant,cancelled:&'a AtomicBool}
impl CancelSocket<'_>{
 fn budget(&self)->io::Result<Duration>{
  if self.cancelled.load(Ordering::Acquire){return Err(io::Error::new(io::ErrorKind::ConnectionAborted,"chat cancelled"));}
  let left=self.until.saturating_duration_since(Instant::now());
  if left.is_zero(){return Err(io::Error::new(io::ErrorKind::TimedOut,"chat deadline"));}
  Ok(left.min(Duration::from_millis(100)))
 }
}
impl Read for CancelSocket<'_>{
 fn read(&mut self,out:&mut [u8])->io::Result<usize>{loop{
  self.socket.set_read_timeout(Some(self.budget()?))?;
  match self.socket.read(out){Err(e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock|io::ErrorKind::Interrupted)=>continue,r=>return r}
 }}
}
impl Write for CancelSocket<'_>{
 fn write(&mut self,data:&[u8])->io::Result<usize>{loop{
  self.socket.set_write_timeout(Some(self.budget()?))?;
  match self.socket.write(data){Err(e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock|io::ErrorKind::Interrupted)=>continue,r=>return r}
 }}
 fn flush(&mut self)->io::Result<()>{self.budget()?;self.socket.flush()}
}
fn serve_chat(socket:TcpStream,address:SocketAddr,config:Arc<ServerConfig>,peer:&[u8],shared:&Shared,
    join:&ServerJoin,bindings:&Mutex<Bindings>,until:Instant,timeout:Duration,after_commit:&impl Fn(SocketAddr,&Request)->bool)->Result<()>{
    let _guard=shared.register()?;
    socket.set_nonblocking(false)?;socket.set_nodelay(true)?;
    let mut socket=CancelSocket{socket,until:until.min(Instant::now()+timeout),cancelled:&shared.cancelled};
    let mut conn=ServerConnection::new(config)?;
    while conn.is_handshaking(){conn.complete_io(&mut socket)?;}
    verify_peer_protocol(conn.peer_certificates(),conn.alpn_protocol(),peer,CHAT_ALPN)?;
    let mut stream=StreamOwned::new(conn,socket);
    stream.sock.until=until.min(Instant::now()+timeout);join.accept(&mut stream,&shared.inbound)?;
    loop{
        stream.sock.until=until;let q=read_request(&mut stream)?;
        let r=shared.process(&q)?;
        if !after_commit(address,&q){return Err(invalid("injected chat response loss").into());}
        stream.sock.until=until.min(Instant::now()+timeout);write_response(&mut stream,&q,&r)?;
        if r.finished{return Ok(());}
        let hints=bindings.lock().map_err(|_|invalid("bindings lock"))?.addresses.clone();
        write_hello(&mut stream,&Hello{session:q.session,token:join.token,hints})?;
    }
}
fn exchange(stream:&mut ClientStream,q:&Request,token:Token,timeout:Duration)->io::Result<(Response,Vec<SocketAddr>)>{
    stream.sock.until=Instant::now()+timeout;write_request(stream,q)?;
    let r=read_response(stream,q)?;
    if r.finished{return Ok((r,Vec::new()));}
    let hello=read_hello(stream)?;
    if hello.session!=q.session||hello.token!=token{return Err(invalid("chat path snapshot mismatch"));}
    Ok((r,hello.hints))
}
#[derive(Debug)]
pub struct ChatStep{pub received:Option<String>,pub outgoing_confirmed:usize,pub peer_closing:bool,pub finished:bool}
pub struct ChatClient<'a>{transport:LiveSender<'a>,received:usize,closing:bool}
impl<'a> ChatClient<'a>{
    pub fn connect(identity:&'a Identity,peer:&'a [u8],addresses:&[SocketAddr],timeout:Duration,policy:HintPolicy)->Result<Self>{
        Ok(Self{transport:LiveSender::connect_protocol(identity,peer,addresses,timeout,policy,CHAT_ALPN)?,received:0,closing:false})
    }
    pub fn report(&self)->&LiveReport{self.transport.report()}
    pub fn active_paths(&self)->usize{self.transport.active_paths()}
    /// One transaction: send optional DATA and independently receive the next
    /// queued remote message. An idle step polls without sending user data.
    pub fn step(&mut self,body:Option<&str>,close:bool)->Result<ChatStep>{
        let t=&mut self.transport;
        if t.stopped||body.is_some()&&(close||self.closing){return Err(invalid("chat stopped or closing").into());}
        let kind=if close||self.closing{CLOSE}else if body.is_some(){DATA}else{POLL};
        let q=Request{kind,session:t.session,seq:t.report.delivery.confirmed as u32,ack:self.received as u32,body:body.unwrap_or("").into()};
        request_valid(&q)?;
        let token=t.token;
        let mut answer=deliver_with(&mut t.paths,t.timeout,&mut t.report.delivery,|s,b|exchange(s,&q,token,b));
        // Recovery cannot manufacture a new receiver. Closing is deliberately
        // conservative: a lost final response is an unknown close outcome.
        if answer.is_none()&&kind!=CLOSE&&t.paths.is_empty(){
            t.recover_paths();
            if !t.paths.is_empty(){answer=deliver_with(&mut t.paths,t.timeout,&mut t.report.delivery,|s,b|exchange(s,&q,token,b));}
        }
        let Some((r,hints))=answer else{
            if kind==DATA{t.report.delivery.uncertain_sequence=Some(q.seq as usize);}
            t.stopped=true;t.paths.clear();return Err(invalid("chat exchange incomplete; inspect delivery state").into());
        };
        if kind==DATA{t.report.delivery.confirmed+=1;}
        let received=if r.body.is_empty(){None}else{self.received+=1;Some(r.body)};
        self.closing=close||r.closing||self.closing;
        if r.finished{t.report.delivery.finished=true;t.stopped=true;t.paths.clear();}
        else{t.expand(hints);}
        Ok(ChatStep{received,outgoing_confirmed:t.report.delivery.confirmed,peer_closing:self.closing,finished:r.finished})
    }
}

#[derive(Debug)]
pub struct ChatProof{pub sent:usize,pub received:usize,pub reverse_confirmed:usize,pub duplicates:usize,pub learned:usize,pub recovered:usize,pub finished:bool}
pub fn prove_chat()->Result<ChatProof>{proof(false)}
fn proof(recover:bool)->Result<ChatProof>{
    let alice=Identity::generate()?;let bob=Identity::generate()?;
    let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
    let listener=TcpListener::bind("127.0.0.1:0")?;let address=listener.local_addr()?;
    let (receiver,control,bindings)=ChatReceiver::new(vec![listener])?;
    control.queue("Bob speaks first")?;
    let timeout=Duration::from_secs(3);
    let server=thread::spawn(move||{
        let fault=std::sync::atomic::AtomicBool::new(false);
        receiver.receive_inner(&bob,&a_pin,timeout,Duration::from_secs(15),|path,q|{
            !(path==address&&q.kind==DATA&&!fault.swap(true,std::sync::atomic::Ordering::SeqCst))
        })
    });
    let outcome=(||->Result<(usize,usize,usize)>{
        let mut client=ChatClient::connect(&alice,&b_pin,&[address],timeout,HintPolicy::KnownIpOnly)?;
        let first=client.step(None,false)?;
        if first.received.as_deref()!=Some("Bob speaks first")||first.outgoing_confirmed!=0{return Err(invalid("idle reverse delivery").into());}
        if !recover{
            bindings.add(TcpListener::bind("127.0.0.1:0")?)?;
            client.step(None,false)?;
            if client.active_paths()!=2{return Err(invalid("idle path expansion").into());}
        }
        control.queue("Bob second")?;
        for path in &mut client.transport.paths{path.score=if path.address==address{Duration::ZERO}else{Duration::from_secs(1)};}
        let a=client.step(Some("Alice after Bob"),false)?;
        if a.received.as_deref()!=Some("Bob second")||a.outgoing_confirmed!=1{return Err(invalid("duplex retry proof").into());}
        let events=control.snapshot(0)?;
        if events.received!=vec!["Alice after Bob"]||events.outgoing_confirmed!=1{return Err(invalid("live receive event proof").into());}
        control.request_close()?;
        let closing=client.step(None,false)?;
        if !closing.peer_closing||closing.received.is_some(){return Err(invalid("remote close signal").into());}
        let final_step=client.step(None,true)?;
        if !final_step.finished{return Err(invalid("chat finish").into());}
        Ok((client.report().learned_paths,client.report().recovered_paths,client.report().delivery.confirmed))
    })();
    let r=server.join().map_err(|_|invalid("chat proof panic"))??;
    let (learned,recovered,sent)=outcome?;
    if sent!=1||r.received!=vec!["Alice after Bob"]||r.outgoing_confirmed!=2||r.duplicates!=1||!r.finished||
       (recover&&(recovered!=1||learned!=0))||(!recover&&(learned!=1||recovered!=0)){
        return Err(invalid("chat proof ledger mismatch").into());
    }
    Ok(ChatProof{sent,received:2,reverse_confirmed:r.outgoing_confirmed,duplicates:r.duplicates,learned,recovered,finished:true})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn cancelled_listener_releases_stalled_handshake(){
        let a=Identity::generate().unwrap();let b=Identity::generate().unwrap();let pin=a.public_certificate().to_vec();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
        let (receiver,control,_)=ChatReceiver::new(vec![listener]).unwrap();
        let server=thread::spawn(move||receiver.receive(&b,&pin,Duration::from_secs(8),Duration::from_secs(20)).unwrap());
        let _stall=TcpStream::connect(addr).unwrap();let start=Instant::now();
        while control.shared.sockets.lock().unwrap().is_empty(){assert!(start.elapsed()<Duration::from_secs(3));thread::sleep(Duration::from_millis(10));}
        let at=Instant::now();control.cancel();assert!(!server.join().unwrap().finished);assert!(at.elapsed()<Duration::from_secs(2));
        assert!(control.queue("after cancel").is_err());
    }
    #[test]
    fn stalled_unauthenticated_socket_does_not_block_valid_peer(){
        let a=Identity::generate().unwrap();let b=Identity::generate().unwrap();let ap=a.public_certificate().to_vec();let bp=b.public_certificate().to_vec();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
        let (receiver,control,_)=ChatReceiver::new(vec![listener]).unwrap();
        let server=thread::spawn(move||receiver.receive(&b,&ap,Duration::from_secs(8),Duration::from_secs(20)).unwrap());
        let _stall=TcpStream::connect(addr).unwrap();
        let start=Instant::now();while control.shared.sockets.lock().unwrap().is_empty(){assert!(start.elapsed()<Duration::from_secs(3));thread::sleep(Duration::from_millis(10));}
        let mut client=ChatClient::connect(&a,&bp,&[addr],Duration::from_secs(3),HintPolicy::KnownIpOnly).unwrap();
        assert_eq!(client.step(Some("valid peer"),false).unwrap().outgoing_confirmed,1);
        assert!(client.step(None,true).unwrap().finished);control.cancel();assert_eq!(server.join().unwrap().received,vec!["valid peer"]);
    }
    #[test]
    fn two_way_chat_idle_growth_and_failover(){let p=prove_chat().unwrap();assert_eq!((p.sent,p.received,p.learned,p.duplicates),(1,2,1,1));assert!(p.finished);}
    #[test]
    fn two_way_chat_recovers_last_socket(){let p=proof(true).unwrap();assert_eq!((p.sent,p.received,p.recovered,p.duplicates),(1,2,1,1));assert!(p.finished);}
    #[test]
    fn refuses_forged_reverse_ack_and_conflicting_data(){
        let s=Shared::default();s.inbound.lock().unwrap().session=Some([1;16]);
        s.outbound.lock().unwrap().messages.push("reply".into());
        let mut q=Request{kind:POLL,session:[1;16],seq:0,ack:1,body:String::new()};
        assert!(s.process(&q).is_err());
        q.ack=0;q.kind=DATA;q.body="first".into();assert_eq!(s.process(&q).unwrap().body,"reply");
        q.body="different".into();assert!(s.process(&q).is_err());
        q.body="first".into();assert!(s.process(&q).is_ok());assert_eq!(s.inbound.lock().unwrap().duplicates,1);
        q.kind=POLL;q.body.clear();q.seq=1;q.ack=1;assert!(s.process(&q).unwrap().body.is_empty());
        q.ack=0;assert!(s.process(&q).is_err());
    }
    #[test]
    fn wire_bounds_and_response_binding(){
        let q=Request{kind:DATA,session:[1;16],seq:0,ack:0,body:"Bonjour مرحبا".into()};
        let mut b=Vec::new();write_request(&mut b,&q).unwrap();assert_eq!(read_request(&mut b.as_slice()).unwrap(),q);
        b[29..33].copy_from_slice(&u32::MAX.to_be_bytes());assert!(read_request(&mut b.as_slice()).is_err());
        let r=Response{closing:false,finished:false,body:"reply".into()};
        let mut b=Vec::new();write_response(&mut b,&q,&r).unwrap();assert_eq!(read_response(&mut b.as_slice(),&q).unwrap(),r);
        b[29]^=1;assert!(read_response(&mut b.as_slice(),&q).is_err());
    }
}
