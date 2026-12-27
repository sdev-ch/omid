// Copyright (c) 2026 SDEV / AIO contributors. SPDX-License-Identifier: AGPL-3.0-only
//! Signed, expiring native contact cards. A signature binds an address claim
//! to the certificate key; it does not prove network address ownership.
use super::{Identity,Result,invalid,candidates,MAX_CERTIFICATE,MAX_PATHS,roots};
use ring::{rand::SystemRandom,signature::{EcdsaKeyPair,ECDSA_P256_SHA256_ASN1_SIGNING}};
use rustls::pki_types::CertificateDer;
use std::{net::SocketAddr,fs::{File,OpenOptions},io::{Read,Write},path::Path,time::{SystemTime,UNIX_EPOCH}};
const MAX_CARD:usize=MAX_CERTIFICATE*2+MAX_PATHS*128+512;
const TTL:u64=86400;
const CLOCK_SKEW:u64=60;
const VERSION:&str="OMID-CONTACT-2";
pub fn hex(bytes:&[u8])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
pub fn fingerprint(cert:&[u8])->String{hex(ring::digest::digest(&ring::digest::SHA256,cert).as_ref())}
fn unhex(value:&str,max:usize)->Result<Vec<u8>>{
 let b=value.as_bytes();if b.is_empty()||b.len()%2!=0||b.len()>max*2||!b.iter().all(|x|x.is_ascii_digit()||matches!(x,b'a'..=b'f')){return Err(invalid("invalid canonical hex").into());}
 (0..b.len()).step_by(2).map(|i|u8::from_str_radix(&value[i..i+2],16).map_err(Into::into)).collect()
}
fn now()->Result<u64>{Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())}
fn validate_time(issued:u64,expires:u64,at:u64)->Result<()>{
 if issued.checked_add(TTL)!=Some(expires)||issued>at.saturating_add(CLOCK_SKEW)||expires<=at{return Err(invalid("contact expired or future").into());}Ok(())
}
fn payload(cert:&[u8],addresses:&[SocketAddr],issued:u64,expires:u64)->String{
 let mut out=format!("{VERSION}\n{}\n{issued}\n{expires}\n",hex(cert));
 for a in addresses{out.push_str(&format!("{a}\n"));}out
}
pub struct Contact{certificate:Vec<u8>,addresses:Vec<SocketAddr>,issued:u64,expires:u64,signature:Vec<u8>}
impl Contact{
 pub fn signed(identity:&Identity,addresses:&[SocketAddr])->Result<Self>{Self::signed_at(identity,addresses,now()?)}
 fn signed_at(identity:&Identity,addresses:&[SocketAddr],issued:u64)->Result<Self>{
  let cert=identity.public_certificate();roots(cert)?;let addresses=candidates(addresses)?;
  let expires=issued.checked_add(TTL).ok_or_else(||invalid("contact clock overflow"))?;
  let rng=SystemRandom::new();
  let key=EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING,identity.private_key.secret_der(),&rng).map_err(|_|invalid("unsupported card signing key"))?;
  let signature=key.sign(&rng,payload(cert,&addresses,issued,expires).as_bytes()).map_err(|_|invalid("card signature"))?.as_ref().to_vec();
  let card=Self{certificate:cert.to_vec(),addresses,issued,expires,signature};card.verify_signature()?;Ok(card)
 }
 fn verify_signature(&self)->Result<()>{
  let der=CertificateDer::from(self.certificate.as_slice());
  let cert=webpki::EndEntityCert::try_from(&der).map_err(|_|invalid("invalid contact certificate"))?;
  cert.verify_signature(webpki::ring::ECDSA_P256_SHA256,payload(&self.certificate,&self.addresses,self.issued,self.expires).as_bytes(),&self.signature).map_err(|_|invalid("contact signature mismatch"))?;
  Ok(())
 }
 pub fn certificate(&self)->&[u8]{&self.certificate}
 pub fn addresses(&self)->&[SocketAddr]{&self.addresses}
 pub fn fingerprint(&self)->String{fingerprint(&self.certificate)}
 pub fn expires(&self)->u64{self.expires}
 pub fn encode(&self)->String{format!("{}{}\n",payload(&self.certificate,&self.addresses,self.issued,self.expires),hex(&self.signature))}
 pub fn parse(value:&str)->Result<Self>{Self::parse_at(value,now()?)}
 fn parse_at(value:&str,at:u64)->Result<Self>{
  if value.len()>MAX_CARD{return Err(invalid("contact too large").into());}
  let mut lines=value.lines();
  if lines.next()!=Some(VERSION){return Err(invalid("signed contact v2 required; recreate old card").into());}
  let cert=unhex(lines.next().ok_or_else(||invalid("missing certificate"))?,MAX_CERTIFICATE)?;
  let issued=lines.next().ok_or_else(||invalid("missing issue time"))?.parse::<u64>()?;
  let expires=lines.next().ok_or_else(||invalid("missing expiry"))?.parse::<u64>()?;
  validate_time(issued,expires,at)?;
  let fields:Vec<_>=lines.collect();if fields.len()<2||fields.len()>MAX_PATHS+1{return Err(invalid("card path count").into());}
  let mut addresses=Vec::new();
  for line in &fields[..fields.len()-1]{
   let addr=line.parse::<SocketAddr>()?;
   if addr.to_string()!=*line||addresses.contains(&addr){return Err(invalid("noncanonical or duplicate address").into());}
   addresses.push(addr);
  }
  let signature=unhex(fields[fields.len()-1],80)?;
  roots(&cert)?;let addresses=candidates(&addresses)?;
  let card=Self{certificate:cert,addresses,issued,expires,signature};
  // Canonical encoding tolerates only CRLF and omission of the final newline
  // (common clipboard transformations), not alternative signed values.
  let normalized=value.replace("\r\n","\n");
  if normalized.trim_end_matches('\n')!=card.encode().trim_end_matches('\n'){return Err(invalid("noncanonical card").into());}
  card.verify_signature()?;Ok(card)
 }
 pub fn load(path:&Path)->Result<Self>{let file=File::open(path)?;let mut value=String::new();file.take((MAX_CARD+1) as u64).read_to_string(&mut value)?;Self::parse(&value)}
 pub fn save_new(&self,path:&Path)->Result<()>{validate_time(self.issued,self.expires,now()?)?;let mut file=OpenOptions::new().write(true).create_new(true).open(path)?;file.write_all(self.encode().as_bytes())?;file.sync_all()?;Ok(())}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn signed_contact_roundtrip_and_address_tamper(){
  let id=Identity::generate().unwrap();let addresses=["127.0.0.1:9010".parse().unwrap(),"[::1]:9010".parse().unwrap()];let at=1000000;
  let c=Contact::signed_at(&id,&addresses,at).unwrap();let raw=c.encode();let d=Contact::parse_at(&raw,at).unwrap();
  assert_eq!(d.fingerprint(),id.fingerprint());assert_eq!(d.addresses(),&addresses);assert_eq!(d.expires(),at+TTL);
  assert!(Contact::parse_at(&raw.replace("127.0.0.1:9010","127.0.0.1:9011"),at).is_err());
  assert!(Contact::parse_at(&raw.replace("127.0.0.1:9010","example.org:9010"),at).is_err());
  assert!(Contact::parse_at(&raw.replace(VERSION,"OMID-CONTACT-1"),at).is_err());
  assert!(Contact::parse_at(&raw.replace('\n',"\r\n"),at).is_ok());
  assert!(Contact::parse_at(&( "x".repeat(MAX_CARD+1)),at).is_err());
 }
 #[test]fn rejects_expiry_future_signature_and_certificate_substitution(){
  let a=Identity::generate().unwrap();let b=Identity::generate().unwrap();let at=1000000;let addr=["127.0.0.1:9042".parse().unwrap()];
  let c=Contact::signed_at(&a,&addr,at).unwrap();let raw=c.encode();
  assert!(Contact::parse_at(&raw,at+TTL).is_err());assert!(Contact::parse_at(&raw,at-CLOCK_SKEW-1).is_err());
  assert!(Contact::parse_at(&raw.replace(&hex(a.public_certificate()),&hex(b.public_certificate())),at).is_err());
  let extended=raw.replace(&format!("\n{at}\n{}\n",at+TTL),&format!("\n{}\n{}\n",at+1,at+TTL+1));assert!(Contact::parse_at(&extended,at+1).is_err());
  let mut bad=c;bad.signature[0]^=1;assert!(Contact::parse_at(&bad.encode(),at).is_err());
 }
}
