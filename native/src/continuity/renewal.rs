//! Ømid peer path renewal: authenticated, bounded in-band reachability.
//! This is an application protocol over existing TLS, not a new cipher or NAT bypass.
use super::*;
pub mod live;
use std::net::SocketAddr;
pub(super) const ALPN:&[u8]=b"omid-continuity/2";
const HELLO:&[u8;4]=b"OMJ2";
const REPLY:&[u8;4]=b"OMH2";
const MAX_HINT_LEN:usize=80;
type Token=[u8;32];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HintPolicy{
    /// Only new ports on IP addresses explicitly supplied in the initial card.
    KnownIpOnly,
    /// Explicit user consent to bounded new unicast IP hints from this pinned peer.
    PeerAdvertised,
}
#[derive(Debug)]
pub struct RenewalReport{
    pub initial_paths:usize,
    pub advertised_paths:usize,
    pub ignored_hints:usize,
    pub new_paths:usize,
    pub delivery:SendReport,
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Join{session:SessionId,token:Token,attach:bool}
#[derive(Debug)]
struct Hello{session:SessionId,token:Token,hints:Vec<SocketAddr>}
fn random_token()->Result<Token>{
    let mut token=[0;32];SystemRandom::new().fill(&mut token).map_err(|_|invalid("join token random"))?;
    if token==[0;32]{return Err(invalid("invalid join token").into());}Ok(token)
}
fn hint_valid(address:SocketAddr)->bool{
    if address.port()==0||address.ip().is_unspecified()||address.ip().is_multicast(){return false;}
    match address{
        SocketAddr::V4(a)=>!a.ip().is_broadcast()&&!a.ip().is_link_local(),
        SocketAddr::V6(a)=>a.scope_id()==0&&!a.ip().is_unicast_link_local()&&a.ip().to_ipv4_mapped().is_none(),
    }
}
fn hint_allowed(address:SocketAddr,initial:&[SocketAddr],policy:HintPolicy)->bool{
    if !hint_valid(address){return false;}
    // A remote peer may not cause a connection to this device's loopback
    // unless the caller has already explicitly used loopback for this contact.
    if address.ip().is_loopback()&&!initial.iter().any(|a|a.ip().is_loopback()){return false;}
    policy==HintPolicy::PeerAdvertised||initial.iter().any(|a|a.ip()==address.ip())
}
fn write_join(w:&mut impl Write,join:&Join)->io::Result<()>{
    if join.session==[0;16]||join.attach==(join.token==[0;32]){return Err(invalid("invalid join"));}
    w.write_all(HELLO)?;w.write_all(&[u8::from(join.attach)])?;w.write_all(&join.session)?;w.write_all(&join.token)?;w.flush()
}
fn read_join(r:&mut impl Read)->io::Result<Join>{
    let mut h=[0;53];r.read_exact(&mut h)?;
    if &h[..4]!=HELLO||h[4]>1{return Err(invalid("join header"));}
    let join=Join{session:h[5..21].try_into().unwrap(),token:h[21..53].try_into().unwrap(),attach:h[4]==1};
    if join.session==[0;16]||join.attach==(join.token==[0;32]){return Err(invalid("invalid join"));}
    Ok(join)
}
fn write_hello(w:&mut impl Write,hello:&Hello)->io::Result<()>{
    if hello.token==[0;32]||hello.hints.len()>MAX_PATHS||hello.hints.iter().any(|a|!hint_valid(*a)){return Err(invalid("hello bounds"));}
    w.write_all(REPLY)?;w.write_all(&hello.session)?;w.write_all(&hello.token)?;w.write_all(&[hello.hints.len() as u8])?;
    for address in &hello.hints{
        let value=address.to_string();
        if value.len()>MAX_HINT_LEN{return Err(invalid("hint length"));}
        w.write_all(&[value.len() as u8])?;w.write_all(value.as_bytes())?;
    }
    w.flush()
}
fn read_hello(r:&mut impl Read)->io::Result<Hello>{
    let mut h=[0;53];r.read_exact(&mut h)?;
    if &h[..4]!=REPLY||h[52] as usize>MAX_PATHS{return Err(invalid("hello header"));}
    let token=h[20..52].try_into().unwrap();
    if token==[0;32]{return Err(invalid("empty token"));}
    let mut hints=Vec::new();
    for _ in 0..h[52]{
        let mut n=[0;1];r.read_exact(&mut n)?;
        if n[0]==0||n[0] as usize>MAX_HINT_LEN{return Err(invalid("hint length"));}
        let mut bytes=vec![0;n[0] as usize];r.read_exact(&mut bytes)?;
        let value=std::str::from_utf8(&bytes).map_err(|_|invalid("hint UTF-8"))?;
        let address=value.parse::<SocketAddr>().map_err(|_|invalid("numeric hint required"))?;
        if !hint_valid(address)||hints.contains(&address){return Err(invalid("invalid or duplicate hint"));}
        hints.push(address);
    }
    Ok(Hello{session:h[4..20].try_into().unwrap(),token,hints})
}
pub(super) struct ServerJoin{token:Token,hints:Vec<SocketAddr>}
impl ServerJoin{
    fn new(listeners:&[TcpListener])->Result<Self>{
        if listeners.is_empty()||listeners.len()>MAX_PATHS{return Err(invalid("listener count").into());}
        let mut hints=Vec::new();
        // Advertise only numeric, explicitly bound addresses, never wildcard
        // addresses or guessed public addresses. Operator explicitly chooses
        // this protocol and its listening interfaces.
        for listener in listeners{
            let address=listener.local_addr()?;
            if hint_valid(address)&&!hints.contains(&address){hints.push(address);}
        }
        Ok(Self{token:random_token()?,hints})
    }
    fn authorize(&self,join:&Join,ledger:&mut Ledger)->io::Result<()>{
        if ledger.finished{return Err(invalid("session finished"));}
        if join.attach{
            if ledger.session!=Some(join.session)||join.token!=self.token{return Err(invalid("join token or session mismatch"));}
        }else{
            if ledger.session.is_some(){return Err(invalid("session already bootstrapped"));}
            ledger.session=Some(join.session);
        }
        Ok(())
    }
    pub(super) fn accept(&self,stream:&mut (impl Read+Write),ledger:&Mutex<Ledger>)->Result<()>{
        let join=read_join(stream)?;
        {
            let mut state=ledger.lock().map_err(|_|invalid("ledger lock"))?;
            self.authorize(&join,&mut state)?;
        }
        let hello=Hello{session:join.session,token:self.token,hints:if join.attach{Vec::new()}else{self.hints.clone()}};
        write_hello(stream,&hello)?;Ok(())
    }
}
fn client_join(path:&mut Path,session:SessionId,token:Option<Token>,deadline:Instant)->Result<Hello>{
    path.stream.sock.until=deadline;
    let join=Join{session,token:token.unwrap_or([0;32]),attach:token.is_some()};
    write_join(&mut path.stream,&join)?;
    let hello=read_hello(&mut path.stream)?;
    if hello.session!=session||token.is_some_and(|t|t!=hello.token||!hello.hints.is_empty()){
        return Err(invalid("wrong session join response").into());
    }
    Ok(hello)
}
fn attach_paths(paths:Vec<Path>,session:SessionId,token:Token,timeout:Duration)->Vec<Path>{
    let deadline=Instant::now()+timeout;
    let (tx,rx)=mpsc::channel();
    thread::scope(|scope|{
        for mut path in paths{
            let tx=tx.clone();
            scope.spawn(move||{
                if client_join(&mut path,session,Some(token),deadline).is_ok(){let _=tx.send(path);}
            });
        }
        drop(tx);
    });
    rx.into_iter().collect()
}
/// A new peer address is learned over the authenticated bootstrap connection,
/// then independently dialed and joined using the recipient's live session token.
/// At most eight active sockets and eight additional distinct hints are attempted.
/// Never bootstrap another receiver or restart a session after ambiguous delivery.
pub fn send_renewable(identity:&Identity,peer:&[u8],initial:&[SocketAddr],messages:&[String],timeout:Duration,policy:HintPolicy)->Result<RenewalReport>{
    check_timeout(timeout)?;
    if messages.is_empty()||messages.len()>MAX_SESSION_MESSAGES||messages.iter().any(|m|m.is_empty()||m.len()>MAX_MESSAGE){
        return Err(invalid("invalid session message batch").into());
    }
    let initial=candidates(initial)?;
    let mut session=[0;16];SystemRandom::new().fill(&mut session).map_err(|_|invalid("session random"))?;
    let mut paths=connect_paths(identity,peer,&initial,timeout,ALPN)?;
    let initial_paths=paths.len();
    if paths.is_empty(){
        return Ok(RenewalReport{initial_paths:0,advertised_paths:0,ignored_hints:0,new_paths:0,delivery:send_frames(paths,session,messages,timeout)});
    }
    let mut first=paths.remove(0);
    let hello=client_join(&mut first,session,None,Instant::now()+timeout)?;
    let mut paths=attach_paths(paths,session,hello.token,timeout);
    // Keep the bootstrap path as the deterministic first transaction candidate;
    // subsequent path ranking uses the existing measured-latency policy.
    first.score=Duration::ZERO;paths.push(first);
    let mut ignored_hints=0;let mut extra=Vec::new();
    for hint in &hello.hints{
        if initial.contains(hint){continue;}
        if !hint_allowed(*hint,&initial,policy)||extra.len()+paths.len()>=MAX_PATHS{ignored_hints+=1;continue;}
        extra.push(*hint);
    }
    let new=if extra.is_empty(){Vec::new()}else{
        let dialed=connect_paths(identity,peer,&extra,timeout,ALPN)?;
        attach_paths(dialed,session,hello.token,timeout)
    };
    let new_paths=new.len();paths.extend(new);
    let delivery=send_frames(paths,session,messages,timeout);
    Ok(RenewalReport{initial_paths,advertised_paths:hello.hints.len(),ignored_hints,new_paths,delivery})
}
pub fn receive_renewable(listeners:Vec<TcpListener>,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration)->Result<ReceiveReport>{
    receive_renewable_inner(listeners,identity,peer,path_timeout,lifetime,|_|true)
}
fn receive_renewable_inner(listeners:Vec<TcpListener>,identity:&Identity,peer:&[u8],path_timeout:Duration,lifetime:Duration,
    after_commit:impl Fn(&Frame)->bool+Sync)->Result<ReceiveReport>{
    let join=ServerJoin::new(&listeners)?;
    receive_with(listeners,identity,peer,path_timeout,lifetime,after_commit,Some(join))
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::sync::atomic::{AtomicBool,Ordering};
    #[test]
    fn join_and_hint_wire_bounds(){
        let j=Join{session:[1;16],token:[2;32],attach:true};
        let mut bytes=Vec::new();write_join(&mut bytes,&j).unwrap();assert_eq!(read_join(&mut bytes.as_slice()).unwrap(),j);
        bytes[4]=3;assert!(read_join(&mut bytes.as_slice()).is_err());
        assert!(write_join(&mut Vec::new(),&Join{token:[0;32],..j}).is_err());
        let h=Hello{session:[1;16],token:[2;32],hints:vec!["127.0.0.1:1234".parse().unwrap(),"[::1]:1234".parse().unwrap()]};
        let mut bytes=Vec::new();write_hello(&mut bytes,&h).unwrap();
        let parsed=read_hello(&mut bytes.as_slice()).unwrap();assert_eq!(parsed.hints,h.hints);assert_eq!(parsed.token,h.token);
        bytes[52]=9;assert!(read_hello(&mut bytes.as_slice()).is_err());
        assert!(write_hello(&mut Vec::new(),&Hello{hints:vec!["0.0.0.0:9".parse().unwrap()],..h}).is_err());
    }
    #[test]
    fn hint_policy_is_bounded_and_explicit(){
        let initial=["192.168.1.10:9000".parse().unwrap()];
        assert!(hint_allowed("192.168.1.10:9001".parse().unwrap(),&initial,HintPolicy::KnownIpOnly));
        assert!(!hint_allowed("192.168.1.11:9001".parse().unwrap(),&initial,HintPolicy::KnownIpOnly));
        assert!(hint_allowed("192.168.1.11:9001".parse().unwrap(),&initial,HintPolicy::PeerAdvertised));
        for addr in ["127.0.0.1:9","0.0.0.0:9","255.255.255.255:9","224.0.0.1:9","169.254.1.2:9","[::1]:9","[fe80::1]:9","[::ffff:127.0.0.1]:9","192.168.1.10:0"]{
            assert!(!hint_allowed(addr.parse().unwrap(),&initial,HintPolicy::PeerAdvertised),"{addr}");
        }
    }
    #[test]
    fn session_epoch_rejects_restart_wrong_token_and_rebootstrap(){
        let original=ServerJoin{token:[3;32],hints:vec![]};
        let restarted=ServerJoin{token:[4;32],hints:vec![]};
        let mut state=Ledger::default();
        let start=Join{session:[1;16],token:[0;32],attach:false};
        original.authorize(&start,&mut state).unwrap();
        assert!(original.authorize(&start,&mut state).is_err());
        let attach=Join{session:[1;16],token:[3;32],attach:true};
        original.authorize(&attach,&mut state).unwrap();
        assert!(restarted.authorize(&attach,&mut Ledger::default()).is_err());
        assert!(restarted.authorize(&attach,&mut state).is_err());
        assert!(original.authorize(&Join{session:[2;16],..attach.clone()},&mut state).is_err());
        assert!(original.authorize(&Join{token:[9;32],..attach},&mut state).is_err());
    }
    #[test]
    fn learns_unknown_path_and_recovers_after_bootstrap_receipt_loss(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let a_pin=alice.public_certificate().to_vec();let b_pin=bob.public_certificate().to_vec();
        let bootstrap=TcpListener::bind("127.0.0.1:0").unwrap();let reserve=TcpListener::bind("127.0.0.1:0").unwrap();
        let first=bootstrap.local_addr().unwrap();let learned=reserve.local_addr().unwrap();
        let timeout=Duration::from_secs(3);
        let server=thread::spawn(move||{
            let injected=AtomicBool::new(false);
            receive_renewable_inner(vec![bootstrap,reserve],&bob,&a_pin,timeout,Duration::from_secs(10),|frame|{
                !(frame.kind==DATA&&frame.seq==0&&!injected.swap(true,Ordering::SeqCst))
            })
        });
        let messages=vec!["Ømid first".into(),"second after renewal".into(),"third".into()];
        let report=send_renewable(&alice,&b_pin,&[first],&messages,timeout,HintPolicy::KnownIpOnly).unwrap();
        assert_eq!(report.initial_paths,1);assert_eq!(report.advertised_paths,2);assert_eq!(report.new_paths,1);
        assert_eq!(report.delivery.established_paths,2);assert_eq!(report.delivery.failed_paths,1);
        assert_eq!(report.delivery.used_paths,vec![learned]);assert_eq!(report.delivery.confirmed,3);
        assert!(report.delivery.finished);assert_eq!(report.delivery.uncertain_sequence,None);
        let received=server.join().unwrap().unwrap();assert_eq!(received.messages,messages);assert_eq!(received.duplicates,1);assert!(received.finished);
        println!("PROOF: one initial endpoint, one learned endpoint, lost bootstrap receipt, three unique ordered messages");
    }
    #[test]
    fn wrong_process_same_certificate_cannot_attach(){
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let bob2=Identity{certificate:bob.certificate.clone(),private_key:bob.private_key.clone_key()};
        let a_pin=alice.public_certificate().to_vec();let a_pin2=a_pin.clone();let b_pin=bob.public_certificate().to_vec();
        let l1=TcpListener::bind("127.0.0.1:0").unwrap();let l2=TcpListener::bind("127.0.0.1:0").unwrap();
        let first=l1.local_addr().unwrap();let second=l2.local_addr().unwrap();
        let timeout=Duration::from_secs(2);
        let s1=thread::spawn(move||receive_renewable(vec![l1],&bob,&a_pin,timeout,Duration::from_secs(4)));
        let s2=thread::spawn(move||receive_renewable(vec![l2],&bob2,&a_pin2,timeout,Duration::from_secs(4)));
        let mut p=connect_paths(&alice,&b_pin,&[first],timeout,ALPN).unwrap().pop().unwrap();
        let session=[8;16];let hello=client_join(&mut p,session,None,Instant::now()+timeout).unwrap();
        let mut wrong=connect_paths(&alice,&b_pin,&[second],timeout,ALPN).unwrap().pop().unwrap();
        assert!(client_join(&mut wrong,session,Some(hello.token),Instant::now()+timeout).is_err());
        let data=Frame{kind:DATA,session,seq:0,body:"original".into()};transact(&mut p.stream,&data,timeout).unwrap();
        let finish=Frame{kind:FINISH,session,seq:1,body:String::new()};transact(&mut p.stream,&finish,timeout).unwrap();
        assert_eq!(s1.join().unwrap().unwrap().messages,vec!["original"]);
        assert!(s2.join().unwrap().unwrap().messages.is_empty());
    }
}
