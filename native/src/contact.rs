//! Portable public contact cards. A card is not proof of identity or address ownership.
use super::{Result,invalid,candidates,MAX_CERTIFICATE,MAX_PATHS,roots};
use std::{net::SocketAddr,fs::{File,OpenOptions},io::{Read,Write},path::Path};
const MAX_CARD:usize=MAX_CERTIFICATE*2+MAX_PATHS*128+64;
pub fn hex(bytes:&[u8])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
pub fn fingerprint(cert:&[u8])->String{hex(ring::digest::digest(&ring::digest::SHA256,cert).as_ref())}
fn unhex(value:&str)->Result<Vec<u8>>{
 let b=value.as_bytes();if b.is_empty()||b.len()%2!=0||b.len()>MAX_CERTIFICATE*2||!b.iter().all(u8::is_ascii_hexdigit){return Err(invalid("invalid public certificate").into());}
 (0..b.len()).step_by(2).map(|i|u8::from_str_radix(&value[i..i+2],16).map_err(Into::into)).collect()
}
pub struct Contact {certificate:Vec<u8>,addresses:Vec<SocketAddr>}
impl Contact {
 pub fn new(certificate:&[u8],addresses:&[SocketAddr])->Result<Self>{
  roots(certificate)?;Ok(Self{certificate:certificate.to_vec(),addresses:candidates(addresses)?})
 }
 pub fn certificate(&self)->&[u8]{&self.certificate}
 pub fn addresses(&self)->&[SocketAddr]{&self.addresses}
 pub fn fingerprint(&self)->String{fingerprint(&self.certificate)}
 pub fn encode(&self)->String{
  let mut out=format!("OMID-CONTACT-1\n{}\n",hex(&self.certificate));for addr in &self.addresses{out.push_str(&format!("{addr}\n"));}out
 }
 pub fn parse(value:&str)->Result<Self>{
  if value.len()>MAX_CARD{return Err(invalid("contact too large").into());}
  let mut lines=value.lines();if lines.next()!=Some("OMID-CONTACT-1"){return Err(invalid("contact version").into());}
  let cert=unhex(lines.next().ok_or_else(||invalid("missing certificate"))?)?;
  let mut addresses=Vec::new();for line in lines{if addresses.len()>=MAX_PATHS{return Err(invalid("too many paths").into());}addresses.push(line.parse::<SocketAddr>()?);}
  Self::new(&cert,&addresses)
 }
 pub fn load(path:&Path)->Result<Self>{let file=File::open(path)?;let mut value=String::new();file.take((MAX_CARD+1) as u64).read_to_string(&mut value)?;Self::parse(&value)}
 pub fn save_new(&self,path:&Path)->Result<()>{let mut file=OpenOptions::new().write(true).create_new(true).open(path)?;file.write_all(self.encode().as_bytes())?;file.sync_all()?;Ok(())}
}
#[cfg(test)]mod tests{
 use super::*;use crate::Identity;
 #[test]fn contact_roundtrip_and_invalid_input(){
  let id=Identity::generate().unwrap();let addresses=["127.0.0.1:9010".parse().unwrap(),"[::1]:9010".parse().unwrap()];
  let c=Contact::new(id.public_certificate(),&addresses).unwrap();let d=Contact::parse(&c.encode()).unwrap();
  assert_eq!(d.fingerprint(),id.fingerprint());assert_eq!(d.addresses(),&addresses);
  assert!(Contact::parse(&c.encode().replace("127.0.0.1:9010","example.org:9010")).is_err());
  assert!(Contact::parse(&c.encode().replace("OMID-CONTACT-1","OMID-CONTACT-2")).is_err());
  assert!(Contact::parse(&("x".repeat(MAX_CARD+1))).is_err());
 }
}
