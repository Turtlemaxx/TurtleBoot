//! What stays on disk: one file for the app, one for the locked sign-ins.
use crate::{export::Key, state::{Account, Settings}, win};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard}};

pub fn folder() -> PathBuf {
    let home = || if crate::MAC { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support") } else { std::env::var_os("APPDATA").unwrap_or_default().into() };
    std::env::var_os("TURTLEBOOT_DATA").map_or_else(|| home().join("TurtleBoot"), PathBuf::from)
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct SavedGame { pub id: u64, pub name: String, pub fav: bool, pub played: i64, pub squad: Vec<u64> }
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Saved { pub settings: Settings, pub groups: Vec<String>, pub accounts: Vec<Account>, pub chosen: Vec<u64>, pub games: Vec<SavedGame>, /// Account whose friends are shown.
    pub friends_of: Option<u64> }

/// Written next to the old file first, so a crash never leaves half a file.
pub fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(data)?; f.sync_all()?; drop(f);
    fs::rename(tmp, path)
}
/// A file that cannot be read is kept as .broken instead of being overwritten.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> (T, bool) {
    let Ok(raw) = fs::read(path) else { return (T::default(), path.exists()) };
    match serde_json::from_slice(&raw) {
        Ok(v) => (v, false),
        Err(_) => { _ = fs::rename(path, path.with_extension("broken")); (T::default(), true) }
    }
}

/// The sign-ins. They are locked by Windows on disk and in memory, and only opened for a request.
#[derive(Clone)]
pub struct Vault(Arc<Mutex<Inner>>);
struct Inner { path: PathBuf, map: BTreeMap<u64, String>, removed: BTreeMap<u64, String> }
impl Vault {
    pub fn open(dir: &Path) -> (Self, bool) {
        let path = dir.join("signins.json");
        let (map, broken) = load(&path);
        (Self(Arc::new(Mutex::new(Inner { path, map, removed: BTreeMap::new() }))), broken)
    }
    /// The key for export files, made from the password. It is kept next to the sign-ins and locked the same way.
    pub fn export_key(&self) -> Option<Key> { Key::read(&win::unseal(&unhex(&fs::read_to_string(self.key_file()).ok()?)?)?) }
    pub fn set_export_key(&self, k: &Key) -> bool { win::seal(&k.bytes()).is_some_and(|s| write(&self.key_file(), hex(&s).as_bytes()).is_ok()) }
    fn key_file(&self) -> PathBuf { self.lock().path.with_file_name("export.key") }
    fn lock(&self) -> MutexGuard<'_, Inner> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn get(&self, id: u64) -> Option<String> { let s = self.lock().map.get(&id).cloned()?; String::from_utf8(win::unseal(&unhex(&s)?)?).ok() }
    pub fn has(&self, id: u64) -> bool { self.lock().map.contains_key(&id) }
    pub fn set(&self, id: u64, cookie: &str) -> bool {
        let Some(s) = win::seal(cookie.as_bytes()) else { return false };
        let mut i = self.lock(); i.map.insert(id, hex(&s)); i.save()
    }
    /// Roblox renews a cookie now and then. Skipped if the account is gone or got another cookie meanwhile.
    pub fn renew(&self, id: u64, old: &str, new: &str) { if self.get(id).as_deref() == Some(old) { self.set(id, new); } }
    pub fn forget(&self, id: u64) { let mut i = self.lock(); if i.map.remove(&id).is_some() { i.save(); } }
    /// Off the disk at once, but still in memory for Undo.
    pub fn remove(&self, ids: &[u64]) { let mut i = self.lock(); for id in ids { if let Some(c) = i.map.remove(id) { i.removed.insert(*id, c); } } i.save(); }
    pub fn undo(&self, ids: &[u64]) { let mut i = self.lock(); for id in ids { if let Some(c) = i.removed.remove(id) { i.map.entry(*id).or_insert(c); } } i.save(); }
    pub fn empty_bin(&self) { self.lock().removed.clear(); }
}
impl Inner { fn save(&self) -> bool { serde_json::to_vec(&self.map).is_ok_and(|v| write(&self.path, &v).is_ok()) } }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn unhex(s: &str) -> Option<Vec<u8>> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect() }
