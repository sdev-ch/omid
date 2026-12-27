#![forbid(unsafe_code)]
use omid_native::{Identity, MAX_CERTIFICATE, MAX_MESSAGE, receive_one, send};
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
fn run()->Result<()>{
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.len()<2||!matches!(args[0].as_str(),"listen"|"send"){return Err("Usage: omid-native listen IP:PORT | send IP:PORT [IP:PORT ...]".into());}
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
