//! Local encrypted identity container. No service or platform credential dependency.
use super::{Identity,Result,invalid,MAX_CERTIFICATE,server_config};
use ring::{aead,pbkdf2,rand::{SystemRandom,SecureRandom}};
use rustls::pki_types::{CertificateDer,PrivatePkcs8KeyDer};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},num::NonZeroU32,path::Path};
use zeroize::Zeroizing;
const MAGIC:&[u8;8]=b"OMIDVLT1";
const HEADER:usize=8+16+12;
const MAX_PRIVATE:usize=4096;
const MAX_FILE:usize=HEADER+8+MAX_CERTIFICATE+MAX_PRIVATE+16;
const ITERATIONS:u32=600_000;
fn key(pass:&[u8],salt:&[u8])->Result<aead::LessSafeKey>{
 if pass.len()<12||pass.len()>1024{return Err(invalid("passphrase must contain 12 to 1024 bytes").into());}
 let mut bytes=Zeroizing::new([0u8;32]);
 pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256,NonZeroU32::new(ITERATIONS).unwrap(),salt,pass,&mut *bytes);
 Ok(aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM,&*bytes).map_err(|_|invalid("vault key"))?))
}
fn encode(identity:&Identity,pass:&[u8])->Result<Vec<u8>>{
 let random=SystemRandom::new();let mut salt=[0;16];let mut nonce=[0;12];
 random.fill(&mut salt).map_err(|_|invalid("random salt"))?;
 random.fill(&mut nonce).map_err(|_|invalid("random nonce"))?;
 let cert=identity.public_certificate();let private=identity.private_key.secret_der();
 if cert.is_empty()||cert.len()>MAX_CERTIFICATE||private.is_empty()||private.len()>MAX_PRIVATE{return Err(invalid("vault identity size").into());}
 let mut header=Vec::from(MAGIC.as_slice());header.extend_from_slice(&salt);header.extend_from_slice(&nonce);
 let mut plain=Zeroizing::new(Vec::with_capacity(8+cert.len()+private.len()+16));
 plain.extend_from_slice(&(cert.len() as u32).to_be_bytes());plain.extend_from_slice(&(private.len() as u32).to_be_bytes());
 plain.extend_from_slice(cert);plain.extend_from_slice(private);
 key(pass,&salt)?.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce),aead::Aad::from(&header),&mut *plain).map_err(|_|invalid("vault encryption"))?;
 header.extend_from_slice(&plain);Ok(header)
}
fn decode(data:&[u8],pass:&[u8])->Result<Identity>{
 if data.len()<HEADER+8+16||data.len()>MAX_FILE||&data[..8]!=MAGIC{return Err(invalid("invalid vault format").into());}
 let salt=&data[8..24];let nonce:[u8;12]=data[24..HEADER].try_into()?;
 let mut buffer=Zeroizing::new(data[HEADER..].to_vec());
 let plain=key(pass,salt)?.open_in_place(aead::Nonce::assume_unique_for_key(nonce),aead::Aad::from(&data[..HEADER]),&mut buffer).map_err(|_|invalid("vault authentication failed"))?;
 if plain.len()<8{return Err(invalid("vault payload").into());}
 let cert_len=u32::from_be_bytes(plain[..4].try_into()?) as usize;
 let key_len=u32::from_be_bytes(plain[4..8].try_into()?) as usize;
 if cert_len==0||cert_len>MAX_CERTIFICATE||key_len==0||key_len>MAX_PRIVATE||plain.len()!=8+cert_len+key_len{return Err(invalid("vault payload size").into());}
 let identity=Identity{certificate:CertificateDer::from(plain[8..8+cert_len].to_vec()),private_key:PrivatePkcs8KeyDer::from(plain[8+cert_len..].to_vec()).into()};
 // Reject corrupted or mismatched certificate/key pairs.
 server_config(&identity,identity.public_certificate())?;
 Ok(identity)
}
/// Exclusive creation: never overwrite an existing identity.
pub fn create(path:&Path,pass:&[u8])->Result<Identity>{
 let identity=Identity::generate()?;let encrypted=encode(&identity,pass)?;
 let mut opts=OpenOptions::new();opts.write(true).create_new(true);
 #[cfg(unix)] {use std::os::unix::fs::OpenOptionsExt;opts.mode(0o600);}
 let mut file=opts.open(path)?;
 if let Err(error)=file.write_all(&encrypted).and_then(|_|file.sync_all()){drop(file);let _=fs::remove_file(path);return Err(error.into());}
 Ok(identity)
}
pub fn load(path:&Path,pass:&[u8])->Result<Identity>{
 let file=File::open(path)?;let mut data=Vec::new();file.take((MAX_FILE+1) as u64).read_to_end(&mut data)?;decode(&data,pass)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn encrypted_identity_roundtrip_and_tamper(){
  let id=Identity::generate().unwrap();let pass=b"long test passphrase";
  let a=encode(&id,pass).unwrap();let b=encode(&id,pass).unwrap();assert_ne!(a,b);
  assert!(!a.windows(id.private_key.secret_der().len()).any(|x|x==id.private_key.secret_der()));
  assert_eq!(decode(&a,pass).unwrap().fingerprint(),id.fingerprint());
  assert!(decode(&a,b"wrong passphrase").is_err());
  let mut bad=a.clone();let last=bad.len()-1;bad[last]^=1;assert!(decode(&bad,pass).is_err());
  assert!(decode(&a[..20],pass).is_err());assert!(encode(&id,b"short").is_err());
 }
 #[test]fn exclusive_vault_and_persistent_tls_identity(){
  let path=std::env::temp_dir().join(format!("omid-vault-{}-{:?}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let pass=b"unique test passphrase";let a=create(&path,pass).unwrap();
  assert!(create(&path,pass).is_err());let b=load(&path,pass).unwrap();assert_eq!(a.fingerprint(),b.fingerprint());
  let peer=Identity::generate().unwrap();let a_pin=a.public_certificate().to_vec();let peer_pin=peer.public_certificate().to_vec();
  let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let addr=listener.local_addr().unwrap();
  let timeout=std::time::Duration::from_secs(3);
  let server=std::thread::spawn(move||super::super::receive_one(&listener,&peer,&a_pin,timeout));
  super::super::send(&b,&peer_pin,&[addr],"persistent",timeout).unwrap();assert_eq!(server.join().unwrap().unwrap(),"persistent");
  std::fs::remove_file(path).unwrap();
 }
}
