#![forbid(unsafe_code)]
pub mod vault;
pub mod contact;
pub mod continuity;
// Native transport preview. No DNS, discovery, signaling, proxy or relay.
use rustls::{
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName},
    server::WebPkiClientVerifier, ClientConfig, ClientConnection, RootCertStore,
    ServerConfig, ServerConnection, StreamOwned,
};
use std::{
    collections::HashSet,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc,mpsc},
    thread,
    time::{Duration,Instant},
};

pub const MAX_MESSAGE: usize = 16 * 1024;
pub const MAX_PATHS: usize = 8;
pub const MAX_CERTIFICATE: usize = 4096;
const NAME: &str = "omid.local";
const ALPN: &[u8] = b"omid-native/1";
const ACK: &[u8; 4] = b"OMA1";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub struct Identity {
    certificate: CertificateDer<'static>,
    private_key: PrivateKeyDer<'static>,
}
impl Identity {
    /// Generate a fresh identity; use the vault module for encrypted persistence.
    pub fn generate() -> Result<Self> {
        let rcgen::CertifiedKey { cert, key_pair } =
            rcgen::generate_simple_self_signed(vec![NAME.to_owned()])?;
        Ok(Self {
            certificate: cert.der().clone(),
            private_key: PrivatePkcs8KeyDer::from(key_pair.serialize_der()).into(),
        })
    }
    pub fn fingerprint(&self) -> String { contact::fingerprint(self.public_certificate()) }
    pub fn public_certificate(&self) -> &[u8] {
        self.certificate.as_ref()
    }
}

fn roots(peer: &[u8]) -> Result<RootCertStore> {
    if peer.is_empty() || peer.len() > MAX_CERTIFICATE {
        return Err(invalid("invalid peer certificate size").into());
    }
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(peer.to_vec()))?;
    Ok(roots)
}
fn client_config(identity: &Identity, peer: &[u8]) -> Result<Arc<ClientConfig>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(roots(peer)?)
        .with_client_auth_cert(vec![identity.certificate.clone()], identity.private_key.clone_key())?;
    config.alpn_protocols = vec![ALPN.to_vec()];
    // No resumption or 0-RTT: require a fresh peer authentication.
    config.resumption = rustls::client::Resumption::disabled();
    Ok(Arc::new(config))
}
fn server_config(identity: &Identity, peer: &[u8]) -> Result<Arc<ServerConfig>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = WebPkiClientVerifier::builder_with_provider(
        Arc::new(roots(peer)?), provider.clone()
    ).build()?;
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![identity.certificate.clone()], identity.private_key.clone_key())?;
    config.alpn_protocols = vec![ALPN.to_vec()];
    config.send_tls13_tickets = 0;
    Ok(Arc::new(config))
}
fn verify_peer(certs: Option<&[CertificateDer<'_>]>, alpn: Option<&[u8]>, pin: &[u8]) -> Result<()> {
    verify_peer_protocol(certs,alpn,pin,ALPN)
}
fn verify_peer_protocol(certs: Option<&[CertificateDer<'_>]>, alpn: Option<&[u8]>, pin: &[u8], protocol: &[u8]) -> Result<()> {
    if alpn != Some(protocol) || !matches!(certs, Some(c) if c.len()==1 && c[0].as_ref()==pin) {
        return Err(invalid("peer identity or protocol does not match").into());
    }
    Ok(())
}
pub fn candidates(addresses: &[SocketAddr]) -> Result<Vec<SocketAddr>> {
    if addresses.is_empty() || addresses.len() > MAX_PATHS {
        return Err(invalid("supply one to eight numeric peer addresses").into());
    }
    let mut seen = HashSet::new();
    let mut output = Vec::new();
    for &address in addresses {
        if address.port()==0 || address.ip().is_unspecified() || address.ip().is_multicast() || match address { SocketAddr::V4(a)=>a.ip().is_broadcast()||a.ip().is_link_local(), SocketAddr::V6(a)=>a.scope_id()!=0||a.ip().is_unicast_link_local()||a.ip().to_ipv4_mapped().is_some() } {
            return Err(invalid("invalid remote endpoint").into());
        }
        if seen.insert(address) { output.push(address); }
    }
    Ok(output)
}

// Each socket operation uses the remaining absolute budget, including TLS handshake reads.
struct DeadlineSocket { socket: TcpStream, until: Instant }
impl DeadlineSocket {
    fn remaining(&self) -> io::Result<Duration> {
        let left=self.until.saturating_duration_since(Instant::now());
        if left.is_zero(){Err(io::Error::new(io::ErrorKind::TimedOut,"direct path deadline"))}else{Ok(left)}
    }
}
impl Read for DeadlineSocket {
    fn read(&mut self, out:&mut [u8])->io::Result<usize>{
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(out)
    }
}
impl Write for DeadlineSocket {
    fn write(&mut self, data:&[u8])->io::Result<usize>{
        self.socket.set_write_timeout(Some(self.remaining()?))?;
        self.socket.write(data)
    }
    fn flush(&mut self)->io::Result<()> {self.remaining()?;self.socket.flush()}
}
fn dial(config:Arc<ClientConfig>,peer:&[u8],address:SocketAddr,until:Instant,protocol:&[u8])
    ->Result<StreamOwned<ClientConnection,DeadlineSocket>> {
    let remaining=until.saturating_duration_since(Instant::now());
    if remaining.is_zero(){return Err(invalid("path deadline").into());}
    let socket=TcpStream::connect_timeout(&address,remaining)?;
    socket.set_nodelay(true)?;
    let mut socket=DeadlineSocket{socket,until};
    let mut conn=ClientConnection::new(config,ServerName::try_from(NAME)?.to_owned())?;
    while conn.is_handshaking(){conn.complete_io(&mut socket)?;}
    verify_peer_protocol(conn.peer_certificates(),conn.alpn_protocol(),peer,protocol)?;
    Ok(StreamOwned::new(conn,socket))
}

/// Race at most eight numeric endpoints under one establishment deadline.
/// Only the first authenticated stream receives application data. Losing streams
/// are dropped; in-flight handshakes finish within their deadline. No retry after
/// sending starts, because a lost receipt makes delivery ambiguous.
pub fn send(
    identity: &Identity, peer: &[u8], addresses: &[SocketAddr], body: &str, timeout: Duration,
) -> Result<SocketAddr> {
    if body.is_empty() || body.len() > MAX_MESSAGE || timeout.is_zero() || timeout > Duration::from_secs(10) {
        return Err(invalid("invalid message or timeout").into());
    }
    let paths=candidates(addresses)?;
    let config=client_config(identity,peer)?;
    let pin=Arc::new(peer.to_vec());
    let until=Instant::now()+timeout;
    let (tx,rx)=mpsc::channel();
    for address in paths {
        let tx=tx.clone();let config=config.clone();let pin=pin.clone();
        thread::Builder::new().name("omid-path".into()).spawn(move||{
            if let Ok(stream)=dial(config,&pin,address,until,ALPN){let _=tx.send((address,stream));}
        })?;
    }
    drop(tx);
    let (address,mut stream)=rx.recv_timeout(until.saturating_duration_since(Instant::now()))
        .map_err(|_|io::Error::new(io::ErrorKind::NotConnected,"no authenticated direct path"))?;
    drop(rx);
    stream.sock.until=Instant::now()+timeout;
    write_message(&mut stream,body)?;
    let mut receipt=[0;4];stream.read_exact(&mut receipt)?;
    if &receipt!=ACK{return Err(invalid("invalid receipt").into());}
    Ok(address)
}

/// One accepted socket, one message. Caller supplies the explicitly trusted peer cert.
/// The acknowledgement means accepted into memory, not durable storage or human reading.
pub fn receive_one(
    listener: &TcpListener, identity: &Identity, peer: &[u8], timeout: Duration,
) -> Result<String> {
    if timeout.is_zero() || timeout > Duration::from_secs(10) {
        return Err(invalid("invalid timeout").into());
    }
    let config = server_config(identity, peer)?;
    let (socket, _) = listener.accept()?;
    socket.set_nodelay(true)?;
    let mut socket=DeadlineSocket{socket,until:Instant::now()+timeout};
    let mut conn = ServerConnection::new(config)?;
    while conn.is_handshaking() { conn.complete_io(&mut socket)?; }
    verify_peer(conn.peer_certificates(), conn.alpn_protocol(), peer)?;
    let mut stream = StreamOwned::new(conn, socket);
    let body = read_message(&mut stream)?;
    stream.write_all(ACK)?;
    stream.flush()?;
    Ok(body)
}

fn write_message(stream: &mut impl Write, body: &str) -> io::Result<()> {
    if body.is_empty() || body.len() > MAX_MESSAGE { return Err(invalid("message size")); }
    stream.write_all(b"OMN1")?;
    stream.write_all(&(body.len() as u32).to_be_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}
fn read_message(stream: &mut impl Read) -> io::Result<String> {
    let mut header = [0; 8];
    stream.read_exact(&mut header)?;
    if &header[..4] != b"OMN1" { return Err(invalid("invalid frame")); }
    let len = u32::from_be_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len==0 || len>MAX_MESSAGE { return Err(invalid("message size")); }
    let mut bytes = vec![0;len];
    stream.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    const TIMEOUT: Duration = Duration::from_secs(3);

    #[test]
    fn valid_authenticated_path_and_pre_send_fallback() {
        let alice = Identity::generate().unwrap();
        let bob = Identity::generate().unwrap();
        let alice_pin = alice.public_certificate().to_vec();
        let bob_pin = bob.public_certificate().to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let good = listener.local_addr().unwrap();
        // A bound socket that is not a peer: the connection attempt cannot authenticate.
        let wrong = TcpListener::bind("127.0.0.1:0").unwrap();
        let bad = wrong.local_addr().unwrap();
        drop(wrong);
        let server = thread::spawn(move || receive_one(&listener,&bob,&alice_pin,TIMEOUT));
        assert_eq!(send(&alice,&bob_pin,&[bad,good],"Ømid direct",TIMEOUT).unwrap(),good);
        assert_eq!(server.join().unwrap().unwrap(),"Ømid direct");
    }
    #[test]
    fn stalled_first_path_does_not_block_authenticated_second_path() {
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let alice_pin=alice.public_certificate().to_vec();let bob_pin=bob.public_certificate().to_vec();
        let stalled=TcpListener::bind("127.0.0.1:0").unwrap();
        let bad=stalled.local_addr().unwrap();
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let good=listener.local_addr().unwrap();
        let server=thread::spawn(move||receive_one(&listener,&bob,&alice_pin,TIMEOUT));
        let start=Instant::now();
        assert_eq!(send(&alice,&bob_pin,&[bad,good],"race",TIMEOUT).unwrap(),good);
        assert!(start.elapsed()<Duration::from_millis(2500),"stalled path delayed good path");
        assert_eq!(server.join().unwrap().unwrap(),"race");drop(stalled);
    }
    #[test]
    fn ipv6_loopback_authenticated_if_available() {
        let listener=match TcpListener::bind("[::1]:0"){Ok(x)=>x,Err(e) if e.kind()==io::ErrorKind::AddrNotAvailable||e.kind()==io::ErrorKind::Unsupported=>{eprintln!("IPv6 unavailable: {e}");return;},Err(e)=>panic!("{e}")};
        let alice=Identity::generate().unwrap();let bob=Identity::generate().unwrap();
        let alice_pin=alice.public_certificate().to_vec();let bob_pin=bob.public_certificate().to_vec();let addr=listener.local_addr().unwrap();
        let server=thread::spawn(move||receive_one(&listener,&bob,&alice_pin,TIMEOUT));
        assert_eq!(send(&alice,&bob_pin,&[addr],"ipv6",TIMEOUT).unwrap(),addr);
        assert_eq!(server.join().unwrap().unwrap(),"ipv6");
    }
    #[test]
    fn wrong_server_certificate_rejected() {
        let alice = Identity::generate().unwrap();
        let bob = Identity::generate().unwrap();
        let impostor = Identity::generate().unwrap();
        let alice_pin = alice.public_certificate().to_vec();
        let bad_pin = impostor.public_certificate().to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || receive_one(&listener,&bob,&alice_pin,TIMEOUT));
        assert!(send(&alice,&bad_pin,&[address],"not sent",TIMEOUT).is_err());
        assert!(server.join().unwrap().is_err());
    }
    #[test]
    fn wrong_client_certificate_rejected() {
        let alice = Identity::generate().unwrap();
        let bob = Identity::generate().unwrap();
        let impostor = Identity::generate().unwrap();
        let bad_pin = impostor.public_certificate().to_vec();
        let bob_pin = bob.public_certificate().to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || receive_one(&listener,&bob,&bad_pin,TIMEOUT));
        assert!(send(&alice,&bob_pin,&[address],"not accepted",TIMEOUT).is_err());
        assert!(server.join().unwrap().is_err());
    }
    #[test]
    fn frame_bounds_and_unicode() {
        let mut bytes = Vec::new();
        write_message(&mut bytes,"bonjour مرحبا").unwrap();
        assert_eq!(read_message(&mut bytes.as_slice()).unwrap(),"bonjour مرحبا");
        assert!(read_message(&mut &b"OMN1\xff\xff\xff\xff"[..]).is_err());
        assert!(read_message(&mut &b"OMN1\x00\x00\x00\x01\xff"[..]).is_err());
        assert!(write_message(&mut Vec::new(),&"a".repeat(MAX_MESSAGE+1)).is_err());
    }
    #[test]
    fn bounded_unique_explicit_candidates() {
        let a:SocketAddr="127.0.0.1:1234".parse().unwrap();
        let b:SocketAddr="[::1]:1234".parse().unwrap();
        assert_eq!(candidates(&[a,b,a]).unwrap(),vec![a,b]);
        assert!(candidates(&[]).is_err());
        assert!(candidates(&[a;MAX_PATHS+1]).is_err());
        assert!(candidates(&["0.0.0.0:1234".parse().unwrap()]).is_err());
        assert!(candidates(&["127.0.0.1:0".parse().unwrap()]).is_err());
    }
}
