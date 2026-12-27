//! Bounded direct multi-path text session. A new ALPN preserves the legacy
//! one-message transport. No external discovery, relay, DNS or service.
use super::*;
pub mod renewal;
use ring::rand::{SecureRandom,SystemRandom};
use std::sync::Mutex;
const SESSION_ALPN:&[u8]=b"omid-continuity/1";
const DATA:u8=1;
const FINISH:u8=2;
pub const MAX_SESSION_MESSAGES:usize=256;
const MAX_ATTEMPTS_PER_LISTENER:usize=4;
const MAX_LIFETIME:Duration=Duration::from_secs(120);
type SessionId=[u8;16];
type ClientStream=StreamOwned<ClientConnection,DeadlineSocket>;

#[derive(Debug,Clone,PartialEq,Eq)]
struct Frame{kind:u8,session:SessionId,seq:u32,body:String}
fn validate(frame:&Frame)->io::Result<()>{
    if frame.seq as usize>MAX_SESSION_MESSAGES{return Err(invalid("session sequence"));}
    match frame.kind{
        DATA if (frame.seq as usize)<MAX_SESSION_MESSAGES&&!frame.body.is_empty()&&frame.body.len()<=MAX_MESSAGE=>Ok(()),
        FINISH if frame.body.is_empty()=>Ok(()),
        _=>Err(invalid("invalid session frame"))
    }
}
fn write_frame(w:&mut impl Write,frame:&Frame)->io::Result<()>{
    validate(frame)?;
    w.write_all(b"OMC1")?;w.write_all(&[frame.kind])?;w.write_all(&frame.session)?;
    w.write_all(&frame.seq.to_be_bytes())?;w.write_all(&(frame.body.len() as u32).to_be_bytes())?;
    w.write_all(frame.body.as_bytes())?;w.flush()
}
fn read_frame(r:&mut impl Read)->io::Result<Frame>{
    let mut h=[0;29];r.read_exact(&mut h)?;
    if &h[..4]!=b"OMC1"{return Err(invalid("session magic"));}
    let kind=h[4];let session=h[5..21].try_into().unwrap();
    let seq=u32::from_be_bytes(h[21..25].try_into().unwrap());
    let len=u32::from_be_bytes(h[25..29].try_into().unwrap()) as usize;
    if len>MAX_MESSAGE||seq as usize>MAX_SESSION_MESSAGES||
       !matches!(kind,DATA|FINISH)||(kind==DATA&&(len==0||seq as usize==MAX_SESSION_MESSAGES))||
       (kind==FINISH&&len!=0){return Err(invalid("session frame bounds"));}
    let mut body=vec![0;len];r.read_exact(&mut body)?;
    let frame=Frame{kind,session,seq,body:String::from_utf8(body).map_err(|_|invalid("invalid UTF-8"))?};
    validate(&frame)?;Ok(frame)
}
fn receipt(frame:&Frame)->[u8;25]{
    let mut out=[0;25];out[..4].copy_from_slice(b"OMR1");out[4]=frame.kind;
    out[5..21].copy_from_slice(&frame.session);out[21..25].copy_from_slice(&frame.seq.to_be_bytes());out
}
fn transact(stream:&mut ClientStream,frame:&Frame,timeout:Duration)->io::Result<()>{
    stream.sock.until=Instant::now()+timeout;
    write_frame(stream,frame)?;
    let mut got=[0;25];stream.read_exact(&mut got)?;
    if got!=receipt(frame){return Err(invalid("receipt does not match session frame"));}
    Ok(())
}
#[derive(Default)]
struct Ledger{session:Option<SessionId>,messages:Vec<String>,finished:bool,duplicates:usize}
impl Ledger{
    // Commit to memory under one lock before acknowledging. All listener paths
    // share this same ledger and the same explicitly pinned remote identity.
    fn apply(&mut self,frame:&Frame)->io::Result<()>{
        validate(frame)?;
        if let Some(id)=self.session{if id!=frame.session{return Err(invalid("different session"));}}
        else{
            if frame.seq!=0||frame.kind!=DATA{return Err(invalid("session must begin at sequence zero"));}
            self.session=Some(frame.session);
        }
        let n=frame.seq as usize;
        if frame.kind==FINISH{
            if n!=self.messages.len(){return Err(invalid("finish sequence mismatch"));}
            self.finished=true;return Ok(());
        }
        if n<self.messages.len(){
            if self.messages[n]!=frame.body{return Err(invalid("conflicting duplicate"));}
            self.duplicates=self.duplicates.saturating_add(1);return Ok(());
        }
        if self.finished||n!=self.messages.len(){return Err(invalid("out-of-order or closed session"));}
        self.messages.push(frame.body.clone());Ok(())
    }
}
struct Path{address:SocketAddr,stream:ClientStream,score:Duration}
/// Explicit states: a confirmed prefix, an optional ambiguous next message,
/// and an independent end-of-session acknowledgment.
#[derive(Debug)]
pub struct SendReport{
    pub established_paths:usize,
    pub confirmed:usize,
    pub uncertain_sequence:Option<usize>,
    pub finished:bool,
    pub failed_paths:usize,
    pub used_paths:Vec<SocketAddr>,
}
#[derive(Debug)]
pub struct ReceiveReport{
    pub messages:Vec<String>,
    pub finished:bool,
    pub duplicates:usize,
}
fn check_timeout(timeout:Duration)->Result<()>{
    if timeout.is_zero()||timeout>Duration::from_secs(10){return Err(invalid("path timeout must be between zero and ten seconds").into());}Ok(())
}
fn connect_paths(identity:&Identity,peer:&[u8],addresses:&[SocketAddr],timeout:Duration,protocol:&[u8])->Result<Vec<Path>>{
    let addresses=candidates(addresses)?;
    let mut config=client_config(identity,peer)?;
    Arc::get_mut(&mut config).ok_or_else(||invalid("configuration already shared"))?.alpn_protocols=vec![protocol.to_vec()];
    let deadline=Instant::now()+timeout;
    let (tx,rx)=mpsc::channel();
    // Join all dialers before returning: no detached handshakes or unlimited
    // workers. A stalled candidate can cost at most the establishment budget.
    thread::scope(|scope|{
        for address in addresses{
            let tx=tx.clone();let config=config.clone();
            scope.spawn(move||{
                let started=Instant::now();
                if let Ok(stream)=dial(config,peer,address,deadline,protocol){
                    let _=tx.send(Path{address,stream,score:started.elapsed()});
                }
            });
        }
        drop(tx);
    });
    let mut paths:Vec<Path>=rx.into_iter().collect();
    paths.sort_by_key(|p|p.score);Ok(paths)
}
fn deliver(paths:&mut Vec<Path>,frame:&Frame,timeout:Duration,report:&mut SendReport)->bool{
    deliver_with(paths,timeout,report,|stream,budget|transact(stream,frame,budget)).is_some()
}
fn deliver_with<T>(paths:&mut Vec<Path>,timeout:Duration,report:&mut SendReport,mut action:impl FnMut(&mut ClientStream,Duration)->io::Result<T>)->Option<T>{
    // A single deadline for this frame across every fallback, not N full timeouts.
    let deadline=Instant::now()+timeout;
    while !paths.is_empty(){
        paths.sort_by_key(|p|p.score);
        let left=deadline.saturating_duration_since(Instant::now());
        if left.is_zero(){return None;}
        // Reserve time for standby paths, while permitting the last path to use
        // all remaining budget. The score is local measured transaction latency.
        let budget=left/(paths.len() as u32);
        if budget.is_zero(){return None;}
        let start=Instant::now();let address=paths[0].address;
        if let Ok(value)=action(&mut paths[0].stream,budget){
            let elapsed=start.elapsed();
            paths[0].score=paths[0].score.mul_f64(0.7)+elapsed.mul_f64(0.3);
            if !report.used_paths.contains(&address){report.used_paths.push(address);}
            return Some(value);
        }
        paths.remove(0);report.failed_paths+=1;
    }
    None
}
/// Ordered, one-direction text batch with multiple concurrently retained TLS
/// connections. Retransmission is safe only while the receiver's shared ledger
/// for this session remains alive. Never reconnect or create a new session
/// automatically after ambiguous delivery.
pub fn send_session(identity:&Identity,peer:&[u8],addresses:&[SocketAddr],messages:&[String],timeout:Duration)->Result<SendReport>{
    check_timeout(timeout)?;
    if messages.is_empty()||messages.len()>MAX_SESSION_MESSAGES||messages.iter().any(|m|m.is_empty()||m.len()>MAX_MESSAGE){
        return Err(invalid("invalid session message batch").into());
    }
    let mut session=[0;16];SystemRandom::new().fill(&mut session).map_err(|_|invalid("session random"))?;
    let paths=connect_paths(identity,peer,addresses,timeout,SESSION_ALPN)?;
    Ok(send_frames(paths,session,messages,timeout))
}
fn send_frames(mut paths:Vec<Path>,session:SessionId,messages:&[String],timeout:Duration)->SendReport{
    let mut report=SendReport{established_paths:paths.len(),confirmed:0,uncertain_sequence:None,finished:false,failed_paths:0,used_paths:Vec::new()};
    for (n,body) in messages.iter().enumerate(){
        if paths.is_empty(){return report;}
        let frame=Frame{kind:DATA,session,seq:n as u32,body:body.clone()};
        if !deliver(&mut paths,&frame,timeout,&mut report){report.uncertain_sequence=Some(n);return report;}
        report.confirmed+=1;
    }
    let finish=Frame{kind:FINISH,session,seq:messages.len() as u32,body:String::new()};
    report.finished=deliver(&mut paths,&finish,timeout,&mut report);
    report
}
fn serve_socket(socket:TcpStream,config:Arc<ServerConfig>,peer:&[u8],ledger:&Mutex<Ledger>,until:Instant,path_timeout:Duration,
    after_commit:&impl Fn(&Frame)->bool,join:Option<&renewal::ServerJoin>)->Result<()>{
    socket.set_nonblocking(false)?;socket.set_nodelay(true)?;
    let mut socket=DeadlineSocket{socket,until:until.min(Instant::now()+path_timeout)};
    let mut conn=ServerConnection::new(config)?;
    while conn.is_handshaking(){conn.complete_io(&mut socket)?;}
    let protocol=if join.is_some(){renewal::ALPN}else{SESSION_ALPN};
    verify_peer_protocol(conn.peer_certificates(),conn.alpn_protocol(),peer,protocol)?;
    let mut stream=StreamOwned::new(conn,socket);
    if let Some(join)=join{stream.sock.until=until.min(Instant::now()+path_timeout);join.accept(&mut stream,ledger)?;}
    loop{
        stream.sock.until=until;
        let frame=read_frame(&mut stream)?;
        ledger.lock().map_err(|_|invalid("ledger lock"))?.apply(&frame)?;
        // Fault injection is private and used by unit tests only. Production
        // supplies a callback which always returns true.
        if !after_commit(&frame){return Err(invalid("simulated receipt loss").into());}
        stream.sock.until=until.min(Instant::now()+path_timeout);
        stream.write_all(&receipt(&frame))?;stream.flush()?;
        if frame.kind==FINISH{return Ok(());}
    }
}
fn receive_inner(listeners:Vec<TcpListener>,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration,
    after_commit:impl Fn(&Frame)->bool+Sync)->Result<ReceiveReport>{
    receive_with(listeners,identity,peer,path_timeout,lifetime,after_commit,None)
}
fn receive_with(listeners:Vec<TcpListener>,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration,
    after_commit:impl Fn(&Frame)->bool+Sync,join:Option<renewal::ServerJoin>)->Result<ReceiveReport>{
    check_timeout(path_timeout)?;
    if listeners.is_empty()||listeners.len()>MAX_PATHS||lifetime.is_zero()||lifetime>MAX_LIFETIME{return Err(invalid("invalid listener count or lifetime").into());}
    let mut config=server_config(identity,peer)?;
    Arc::get_mut(&mut config).ok_or_else(||invalid("configuration already shared"))?.alpn_protocols=vec![if join.is_some(){renewal::ALPN.to_vec()}else{SESSION_ALPN.to_vec()}];
    for listener in &listeners{listener.set_nonblocking(true)?;}
    let ledger=Mutex::new(Ledger::default());let until=Instant::now()+lifetime;
    thread::scope(|scope|{
        for listener in listeners{
            let config=config.clone();let ledger=&ledger;let after_commit=&after_commit;let join=join.as_ref();
            scope.spawn(move||{
                let mut attempts=0;
                while Instant::now()<until&&attempts<MAX_ATTEMPTS_PER_LISTENER{
                    if ledger.lock().map(|l|l.finished).unwrap_or(true){break;}
                    match listener.accept(){
                        Ok((socket,_))=>{
                            attempts+=1;
                            let _=serve_socket(socket,config.clone(),peer,ledger,until,path_timeout,after_commit,join);
                        }
                        Err(e) if e.kind()==io::ErrorKind::WouldBlock=>thread::sleep(Duration::from_millis(10)),
                        Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                        Err(_)=>break,
                    }
                }
            });
        }
    });
    let ledger=ledger.into_inner().map_err(|_|invalid("ledger lock"))?;
    Ok(ReceiveReport{messages:ledger.messages,finished:ledger.finished,duplicates:ledger.duplicates})
}
/// Receive a bounded session using shared in-memory state. A returned message
/// means it was committed to memory before receipt, not durably saved or read.
pub fn receive_session(listeners:Vec<TcpListener>,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration)->Result<ReceiveReport>{
    receive_inner(listeners,identity,peer,path_timeout,lifetime,|_|true)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::sync::atomic::{AtomicBool,Ordering};
    fn frame(seq:u32,body:&str)->Frame{Frame{kind:DATA,session:[7;16],seq,body:body.into()}}
    #[test]
    fn frames_are_bounded_and_receipts_bound_to_sequence(){
        let a=frame(0,"bonjour مرحبا");let mut bytes=Vec::new();write_frame(&mut bytes,&a).unwrap();
        assert_eq!(read_frame(&mut bytes.as_slice()).unwrap(),a);
        assert_ne!(receipt(&a),receipt(&frame(1,"bonjour مرحبا")));
        let mut other=a.clone();other.session=[8;16];assert_ne!(receipt(&a),receipt(&other));
        bytes[25..29].copy_from_slice(&u32::MAX.to_be_bytes());assert!(read_frame(&mut bytes.as_slice()).is_err());
        assert!(write_frame(&mut Vec::new(),&frame(0,&"x".repeat(MAX_MESSAGE+1))).is_err());
    }
    #[test]
    fn ledger_rejects_conflicts_gaps_cross_session_and_post_finish(){
        let mut ledger=Ledger::default();
        assert!(ledger.apply(&frame(1,"gap")).is_err());
        ledger.apply(&frame(0,"first")).unwrap();ledger.apply(&frame(0,"first")).unwrap();
        assert_eq!(ledger.duplicates,1);assert_eq!(ledger.messages.len(),1);
        assert!(ledger.apply(&frame(0,"changed")).is_err());
        let mut wrong=frame(1,"other");wrong.session=[8;16];assert!(ledger.apply(&wrong).is_err());
        let finish=Frame{kind:FINISH,session:[7;16],seq:1,body:String::new()};
        ledger.apply(&finish).unwrap();ledger.apply(&finish).unwrap();
        assert!(ledger.apply(&frame(1,"late")).is_err());
    }
    #[test]
    fn live_paths_failover_after_commit_without_duplicate(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
        let l1=TcpListener::bind("127.0.0.1:0").unwrap();let l2=TcpListener::bind("127.0.0.1:0").unwrap();
        let addresses=[l1.local_addr().unwrap(),l2.local_addr().unwrap()];
        let timeout=Duration::from_secs(3);
        let server=thread::spawn(move||{
            let injected=AtomicBool::new(false);
            receive_inner(vec![l1,l2],&bob,&a_pin,timeout,Duration::from_secs(10),|f|{
                !(f.kind==DATA&&f.seq==1&&!injected.swap(true,Ordering::SeqCst))
            })
        });
        let messages=vec!["first".into(),"receipt lost".into(),"third".into()];
        let report=send_session(&alice,&b_pin,&addresses,&messages,timeout).unwrap();
        assert_eq!(report.established_paths,2);assert_eq!(report.confirmed,3);
        assert_eq!(report.failed_paths,1);assert_eq!(report.used_paths.len(),2);assert!(report.finished);
        assert_eq!(report.uncertain_sequence,None);
        let received=server.join().unwrap().unwrap();assert_eq!(received.messages,messages);
        assert_eq!(received.duplicates,1);assert!(received.finished);
    }
    #[test]
    fn all_paths_lost_reports_ambiguity_without_false_receipt(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
        let timeout=Duration::from_secs(2);
        let server=thread::spawn(move||receive_inner(vec![listener],&bob,&a_pin,timeout,Duration::from_secs(3),|_|false));
        let report=send_session(&alice,&b_pin,&[addr],&["ambiguous".into(),"not sent".into()],timeout).unwrap();
        assert_eq!(report.confirmed,0);assert_eq!(report.uncertain_sequence,Some(0));assert!(!report.finished);
        let received=server.join().unwrap().unwrap();assert_eq!(received.messages,vec!["ambiguous"]);assert!(!received.finished);
    }
    #[test]
    fn wrong_pin_and_unreachable_path_never_confirm(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();let wrong=Identity::generate().unwrap();
        let a_pin=alice.public_certificate().to_vec();let wrong_pin=wrong.public_certificate().to_vec();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
        let server=thread::spawn(move||receive_session(vec![listener],&bob,&a_pin,Duration::from_secs(1),Duration::from_secs(2)));
        let report=send_session(&alice,&wrong_pin,&[addr],&["not sent".into()],Duration::from_secs(1)).unwrap();
        assert_eq!(report.established_paths,0);assert_eq!(report.confirmed,0);assert_eq!(report.uncertain_sequence,None);
        assert!(server.join().unwrap().unwrap().messages.is_empty());
    }
}
