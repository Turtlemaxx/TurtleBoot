//! The export file: accounts with their sign-ins, locked with a password of the user.
//! Argon2id turns the password into a key, XChaCha20-Poly1305 locks the file and notices every change to it.
use crate::store::{hex, unhex};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::{Aead, Payload}};
use serde::{Deserialize, Serialize};

pub const END: &str = "turtleboot";
pub const SHORTEST: usize = 8;
const KIND: &str = "TurtleBoot export 1";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Entry { pub id: u64, pub user: String, pub name: String, pub group: String, pub cookie: String }
#[derive(Serialize, Deserialize)]
struct Paper { kind: String, salt: String, nonce: String, data: String }

pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("the system has no random numbers"); b }
/// Locks data with a key: nonce first, then the locked bytes. `about` has to be the same for opening.
pub fn lock(key: &[u8; 32], data: &[u8], about: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; 24] = random();
    let mut out = nonce.to_vec();
    out.extend(XChaCha20Poly1305::new(key.into()).encrypt(&nonce.into(), Payload { msg: data, aad: about }).ok()?);
    Some(out)
}
pub fn unlock(key: &[u8; 32], data: &[u8], about: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = data.split_first_chunk::<24>()?;
    XChaCha20Poly1305::new(key.into()).decrypt(nonce.into(), Payload { msg: rest, aad: about }).ok()
}

/// What the app remembers instead of the password. It opens files made with it, so it is kept locked like a sign-in.
#[derive(Clone, PartialEq)]
pub struct Key { salt: [u8; 16], key: [u8; 32] }
impl Key {
    pub fn new(password: &str) -> Option<Self> { Self::with(password, random()) }
    fn with(password: &str, salt: [u8; 16]) -> Option<Self> {
        let mut key = [0; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(64 * 1024, 3, 1, Some(32)).ok()?).hash_password_into(password.as_bytes(), &salt, &mut key).ok()?;
        Some(Self { salt, key })
    }
    pub fn bytes(&self) -> Vec<u8> { [&self.salt[..], &self.key[..]].concat() }
    pub fn read(b: &[u8]) -> Option<Self> { let (salt, key) = b.split_first_chunk::<16>()?; Some(Self { salt: *salt, key: key.try_into().ok()? }) }
}

pub fn write(key: &Key, l: &[Entry]) -> Option<String> {
    let salt = hex(&key.salt);
    let all = lock(&key.key, &serde_json::to_vec(l).ok()?, format!("{KIND}{salt}").as_bytes())?;
    serde_json::to_string_pretty(&Paper { kind: KIND.into(), nonce: hex(&all[..24]), data: hex(&all[24..]), salt }).ok()
}
/// The error is ready to be shown.
pub fn read(text: &[u8], password: &str) -> Result<Vec<Entry>, &'static str> {
    const NOT: &str = "This is not a TurtleBoot export.";
    let p: Paper = serde_json::from_slice(text).map_err(|_| NOT)?;
    if p.kind != KIND { return Err(if p.kind.starts_with("TurtleBoot") { "This file needs a newer TurtleBoot." } else { NOT }); }
    let (Some(salt), Some(all)) = (unhex(&p.salt).and_then(|s| s.try_into().ok()), unhex(&(p.nonce + &p.data))) else { return Err(NOT) };
    let key = Key::with(password, salt).ok_or(NOT)?;
    let open = unlock(&key.key, &all, format!("{KIND}{}", p.salt).as_bytes()).ok_or("Wrong password, or the file is damaged.")?;
    serde_json::from_slice(&open).map_err(|_| NOT)
}
