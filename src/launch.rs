//! Starts Roblox as chosen accounts and keeps an eye on the windows.
use crate::{engine::{Core, Event}, web::{Fail, Kind, encode}, win::{self, Proc}};
use std::{collections::HashSet, fs, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

// ---------- links ----------
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Target { #[default] Any, /// One running server.
    Server(String), /// Invite code of a private server.
    Private(String), /// roblox.com/share link: code and type.
    Share(String, String), /// To a friend of account `by`. The others do not have to know that friend.
    Friend { by: u64, user: u64, name: String } }

/// The place number in a game link, or a bare number.
pub fn place_id(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Ok(n) = s.parse() { return Some(n); }
    let at = ["/games/", "placeId=", "placeid=", "experiences/start?placeId="].iter().find_map(|k| s.find(k).map(|i| i + k.len()))?;
    s[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}
/// Reads everything people paste: game links, private servers, share links and server ids. Place 0 is only known by Roblox.
pub fn read_link(text: &str, game: Option<u64>) -> Option<(u64, Target)> {
    let s = text.trim();
    let after = |keys: &[&str]| keys.iter().find_map(|k| {
        let i = s.find(k)? + k.len();
        Some(s[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect::<String>()).filter(|v| !v.is_empty())
    });
    let server = |v: &str| v.len() == 36 && v.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if s.contains("share") && let Some(code) = after(&["?code=", "&code="]) { return Some((0, Target::Share(code, after(&["type="]).unwrap_or("Server".into())))); }
    let place = place_id(s).or(game)?;
    if let Some(c) = after(&["privateServerLinkCode=", "linkCode="]) { return Some((place, Target::Private(c))); }
    if let Some(id) = after(&["gameInstanceId=", "gameId="]).filter(|v| server(v)) { return Some((place, Target::Server(id))); }
    if server(s) { return Some((game?, Target::Server(s.into()))); }
    place_id(s).map(|p| (p, Target::Any))
}
/// The same kind of link the Play button on the website opens. `tracker` lets us find the window again.
pub fn play_link(ticket: &str, place: u64, to: &Target, tracker: u64) -> String {
    let (kind, more) = match to {
        Target::Any | Target::Share(..) | Target::Friend { .. } => ("RequestGame", String::new()),
        Target::Server(id) => ("RequestGameJob", format!("&gameId={}", encode(id))),
        Target::Private(code) => ("RequestPrivateGame", format!("&accessCode=&linkCode={}", encode(code))),
    };
    let url = format!("https://assetgame.roblox.com/game/PlaceLauncher.ashx?request={kind}&browserTrackerId={tracker}&placeId={place}{more}&isPlayTogetherGame=false");
    format!("roblox-player:1+launchmode:play+gameinfo:{ticket}+launchtime:{}+placelauncherurl:{}+browsertrackerid:{tracker}+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp", now_ms(), encode(&url))
}

// ---------- which Roblox ----------
#[derive(Clone, Debug, PartialEq)]
pub enum Starter { /// What Windows opens for a Play button, for example TurtleStrap. Program and its arguments with %1.
    Link(PathBuf, String), Direct(PathBuf) }

/// Splits `"C:\some\app.exe" -player "%1"`.
pub fn split_command(c: &str) -> Option<(PathBuf, String)> {
    let c = c.trim();
    let (exe, rest) = if let Some(c) = c.strip_prefix('"') { c.split_once('"')? } else { c.split_once(' ').unwrap_or((c, "%1")) };
    Some((exe.into(), if rest.contains("%1") { rest.trim().into() } else { "\"%1\"".into() }))
}
/// Other launcher that is set up on this PC and its name.
#[cfg(windows)]
pub fn launcher() -> Option<(String, Starter)> {
    let (exe, args) = split_command(&win::play_command()?)?;
    let name = exe.file_stem()?.to_str()?.to_owned();
    (exe.exists() && !name.to_lowercase().starts_with("roblox")).then_some((name, Starter::Link(exe, args)))
}
/// On a Mac there is only Roblox itself.
#[cfg(target_os = "macos")]
pub fn launcher() -> Option<(String, Starter)> { None }
#[cfg(target_os = "macos")]
pub fn roblox() -> Option<Starter> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [PathBuf::from("/Applications"), home.join("Applications")].into_iter().map(|d| d.join("Roblox.app/Contents/MacOS/RobloxPlayer")).find(|p| p.exists()).map(Starter::Direct)
}
#[cfg(windows)]
pub fn roblox() -> Option<Starter> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Roblox\Versions");
    let mut l: Vec<_> = fs::read_dir(root).ok()?.flatten().map(|d| d.path().join("RobloxPlayerBeta.exe")).filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
    l.sort();
    l.pop().map(|(_, p)| Starter::Direct(p)).or_else(|| { let (e, a) = split_command(&win::play_command()?)?; e.exists().then_some(Starter::Link(e, a)) })
}
/// TurtleStrap can swap the account of every launch. That would start the wrong one.
fn swaps_accounts(exe: &Path) -> bool {
    let Some(raw) = exe.file_stem().filter(|n| n.eq_ignore_ascii_case("TurtleStrap")).and_then(|_| fs::read(exe.with_file_name("settings.json")).ok()) else { return false };
    let v: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
    matches!(v["launchAccountMode"].as_str(), Some("ask" | "fixed"))
}
fn start(how: &Starter, link: &str) -> Result<(), Fail> {
    if link.contains(['"', ' ', '\n']) { return Err(Fail::Other("Roblox sent an unknown ticket".into())); }
    launch(how, link).map_err(|e| Fail::Other(format!("Could not start Roblox: {e}")))
}
/// The player itself takes the link. A normal launch through macOS would only bring the open Roblox to the front.
#[cfg(target_os = "macos")]
fn launch(how: &Starter, link: &str) -> std::io::Result<()> { let (Starter::Direct(exe) | Starter::Link(exe, _)) = how; win::spawn(exe, &["-protocolString", link]) }
#[cfg(windows)]
fn launch(how: &Starter, link: &str) -> std::io::Result<()> {
    use std::{os::windows::process::CommandExt, process::Command};
    let mut c = match how {
        Starter::Link(exe, args) => { let mut c = Command::new(exe); c.raw_arg(args.replace("%1", link)); if let Some(d) = exe.parent() { c.current_dir(d); } c }
        Starter::Direct(exe) => { let mut c = Command::new(exe); c.arg(link); if let Some(d) = exe.parent() { c.current_dir(d); } c }
    };
    c.spawn().map(drop)
}

// ---------- log files ----------
/// Reads on from where it stopped: which place and server the window is in. Place 0 is the Roblox menu.
#[derive(Clone, Debug, Default)]
pub struct Log { path: PathBuf, at: u64, rest: Vec<u8>, pub place: Option<u64>, pub server: String }
impl Log {
    /// The log of the window that started at `since` and belongs to `account`.
    fn find(dir: &Path, since: i64, account: u64) -> Option<Self> {
        let tag = format!("userid:{account},");
        fs::read_dir(dir).ok()?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "log")).find_map(|f| {
            let made = f.metadata().ok()?.created().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64;
            if !(since - 5_000..since + 60_000).contains(&made) { return None; }
            let mut head = vec![];
            fs::File::open(f.path()).ok()?.take(2 << 20).read_to_end(&mut head).ok()?;
            String::from_utf8_lossy(&head).contains(&tag).then(|| Self { path: f.path(), ..Self::default() })
        })
    }
    fn read(&mut self) {
        let Ok(mut f) = fs::File::open(&self.path) else { return };
        if f.seek(SeekFrom::Start(self.at)).is_err() { return; }
        let Ok(n) = f.take(16 << 20).read_to_end(&mut self.rest) else { return };
        self.at += n as u64;
        let Some(end) = self.rest.iter().rposition(|b| *b == b'\n') else { return };
        let done: Vec<u8> = self.rest.drain(..=end).collect();
        for l in String::from_utf8_lossy(&done).lines() { self.line(l); }
    }
    pub fn line(&mut self, l: &str) {
        if let Some((_, r)) = l.split_once("! Joining game '") {
            let mut p = r.split('\'');
            if let (Some(id), Some(place)) = (p.next(), p.next().and_then(|r| r.trim().strip_prefix("place ")?.split(' ').next()?.parse().ok())) { self.server = id.into(); self.place = Some(place); }
        } else if l.contains("[FLog::SingleSurfaceApp] leaveUGCGameInternal") { self.place = Some(0); self.server.clear(); }
    }
}

// ---------- windows we started ----------
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub account: u64, /// What the window is counted under. 0 is the Roblox menu.
    pub game: u64, pub pid: u32, pub started: i64, pub tracker: u64,
    #[serde(skip)] pub log: Option<Log>, #[serde(skip)] pub place: u64, #[serde(skip)] pub mb: u32, #[serde(skip)] pub window: Option<isize>,
}

/// Roblox process names, lock names and log folder. Tests use their own, so they never touch a real game.
pub struct Names { pub exe: String, pub locks: Vec<String>, pub logs: PathBuf }
impl Names {
    #[cfg(target_os = "macos")]
    pub fn real() -> Self { Self { exe: "RobloxPlayer".into(), locks: vec!["/RobloxPlayerUniq".into()], logs: PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Logs/Roblox") } }
    #[cfg(windows)]
    pub fn real() -> Self {
        Self { exe: "RobloxPlayerBeta.exe".into(), locks: ["ROBLOX_singletonEvent", "ROBLOX_singletonMutex"].map(String::from).to_vec(), logs: PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Roblox\logs") }
    }
}
/// Roblox without a window that waits next to the clock. It holds no game, but takes over new launches and the lock.
fn waits_in_tray(p: &Proc) -> bool {
    let Some(l) = &p.line else { return false };
    if crate::MAC { return l.contains("-launchToTray") || l.contains("--launch-to-tray"); } // a link from the browser is not in the arguments there
    p.window.is_none() && (l.contains("--launch-to-tray") || (!l.contains("roblox-player:") && !l.contains("roblox:") && now_ms() - p.started > 10_000))
}
/// Clears the way for one more window.
fn make_room(c: &Core, several: bool) -> Result<(), Fail> {
    let young = win::processes(&c.names.exe).iter().map(|p| now_ms() - p.started).min().unwrap_or(i64::MAX);
    if let Some(ms) = (c.settle.as_millis() as i64).checked_sub(young).filter(|m| *m > 0) { std::thread::sleep(Duration::from_millis(ms as u64)); }
    let (tray, games): (Vec<Proc>, Vec<Proc>) = win::processes(&c.names.exe).into_iter().partition(waits_in_tray);
    if !crate::MAC { for p in tray { win::end(p.pid, p.started); } } // on a Mac it does not take over a direct start
    if several && (crate::MAC || !games.is_empty()) { // there the lock can also be left over from a crash
        let (_, blocked) = win::free_names(&games.iter().map(|p| p.pid).collect::<Vec<_>>(), &c.names.locks);
        if !blocked.is_empty() { return Err(Fail::Other("A Roblox window runs as administrator. Close it first".into())); }
    }
    Ok(())
}

pub struct Job { pub ids: Vec<u64>, pub place: u64, pub to: Target, pub same: bool, pub several: bool, pub pause: u64, pub how: Starter }

/// Runs on its own thread, one account after the other.
pub fn run(c: &Core, mut j: Job, stop: &AtomicBool) {
    let fail = |id, f: Fail| c.send(Event::Missed(id, f));
    // a link may only name an invite, and a place may belong to a bigger game
    let first = j.ids[0];
    if let Target::Share(code, kind) = &j.to {
        match c.web.share(first, code, kind) {
            Ok((place, code)) => { j.place = place; j.to = code.map_or(Target::Any, Target::Private); }
            Err(f) => { for id in &j.ids { fail(*id, f.clone()); } return c.send(Event::Launched); }
        }
    }
    // friends move around, so this looks again right before the start
    if let Target::Friend { by, user, name } = &j.to {
        let r = c.web.presence(*by, &[*user]).map(|(l, _)| l.into_iter().find(|p| p.0 == *user).map(|p| p.1).unwrap_or_default());
        let why = match r {
            Ok(p) if !p.server.is_empty() => { j.place = p.place; j.to = Target::Server(p.server); None }
            Ok(p) if p.kind == Kind::Playing => Some(Fail::Other(format!("{name} does not let others join"))),
            Ok(_) => Some(Fail::Other(format!("{name} is not in a game anymore"))),
            Err(Fail::SignedOut) => Some(Fail::Other(format!("The account that knows {name} is signed out"))),
            Err(f) => Some(f),
        };
        if let Some(f) = why { for id in &j.ids { fail(*id, f.clone()); } return c.send(Event::Launched); }
    }
    let game = c.web.game(j.place).map_or(j.place, |g| { let id = g.id; c.send(Event::Game(g, true)); id });
    if let Starter::Link(exe, _) = &j.how && swaps_accounts(exe) {
        for id in &j.ids { fail(*id, Fail::Other("TurtleStrap picks its own account. Set it to the browser's account".into())); }
        return c.send(Event::Launched);
    }
    let quit = |ms: u64| { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if stop.load(Relaxed) { return true; } std::thread::sleep(Duration::from_millis(50)); } stop.load(Relaxed) };
    let mut joined = 0;
    for (n, id) in j.ids.iter().copied().enumerate() {
        if quit(if joined > 0 { j.pause * 1000 } else { 0 }) { return; }
        match one(c, &j, id, game, n + 1 < j.ids.len(), &quit) {
            Ok(Some(server)) => { joined += 1; if j.same && j.to == Target::Any && let Some(s) = server { j.to = Target::Server(s); } }
            Ok(None) => return,
            Err(f) => fail(id, f),
        }
    }
    c.send(Event::Launched);
}
/// Starts one account and waits for its window. `Ok(None)` means stopped, otherwise the server it joined if the others need it.
#[allow(clippy::type_complexity)]
fn one(c: &Core, j: &Job, id: u64, game: u64, more: bool, quit: &dyn Fn(u64) -> bool) -> Result<Option<Option<String>>, Fail> {
    c.close(&[id]); // an account can only play once
    let ticket = c.web.ticket(id)?;
    if quit(0) { return Ok(None); }
    make_room(c, j.several)?;
    let tracker = 100_000_000_000 + (now_ms() as u64).wrapping_mul(6_364_136_223_846_793_005) % 900_000_000_000;
    let tag = format!("browsertrackerid:{tracker}");
    start(&j.how, &play_link(&ticket, j.place, &j.to, tracker))?;
    let find = || win::processes(&c.names.exe).into_iter().filter(|p| p.line.as_ref().is_some_and(|l| l.contains(&tag))).max_by_key(|p| (p.window.is_some(), p.started));
    // the launcher may have to update Roblox first
    let (begin, mut seen) = (Instant::now(), None);
    let p = loop {
        match find() {
            Some(p) if p.window.is_some() || seen.is_some_and(|t: Instant| t.elapsed() > c.patience) => break p,
            Some(_) => { seen.get_or_insert_with(Instant::now); }
            None if seen.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) => return Err(Fail::Other("Roblox closed again".into())),
            None if seen.is_none() && begin.elapsed() > c.patience * 5 => return Err(Fail::Other("Roblox did not open".into())),
            None => {}
        }
        if quit(400) { return Ok(None); }
    };
    let mut t = Track { account: id, game, pid: p.pid, started: p.started, tracker, log: None, place: j.place, mb: 0, window: p.window };
    c.tracks.lock().unwrap().push(t.clone());
    c.save_tracks();
    c.send(Event::Up(id, game, p.started / 1000));
    if !(more && j.same && j.to == Target::Any) { return Ok(Some(None)); }
    let begin = Instant::now();
    while begin.elapsed() < c.patience * 2 {
        if t.log.is_none() { t.log = Log::find(&c.names.logs, t.started, id); }
        if let Some(l) = &mut t.log { l.read(); if !l.server.is_empty() { return Ok(Some(Some(l.server.clone()))); } }
        if quit(500) { return Ok(None); }
    }
    c.send(Event::Say("Could not see the first server, the others may land in different ones".into()));
    Ok(Some(None))
}

/// Watches the windows for as long as the app runs.
pub fn watch(c: &Arc<Core>) {
    let mut free: HashSet<(u32, i64)> = HashSet::new();
    let mut last = (vec![], 0);
    loop {
        let all = win::processes(&c.names.exe);
        // a window opened by the browser would close the others, so the lock goes there too
        if c.several.load(Relaxed) {
            let new: Vec<&Proc> = all.iter().filter(|p| p.window.is_some() && now_ms() - p.started > c.settle.as_millis() as i64 && !free.contains(&(p.pid, p.started))).collect();
            if !new.is_empty() { win::free_names(&new.iter().map(|p| p.pid).collect::<Vec<_>>(), &c.names.locks); free.extend(new.iter().map(|p| (p.pid, p.started))); }
        }
        free.retain(|k| all.iter().any(|p| (p.pid, p.started) == *k));
        let mut tracks = c.tracks.lock().unwrap().clone();
        tracks.retain_mut(|t| {
            let Some(p) = all.iter().find(|p| p.pid == t.pid && p.started == t.started) else { return false };
            if p.window.is_none() && (t.window.is_some() || now_ms() - t.started > 90_000) { return false; }
            (t.window, t.mb) = (p.window, win::memory(p.pid));
            if t.log.is_none() { t.log = Log::find(&c.names.logs, t.started, t.account); }
            if let Some(l) = &mut t.log {
                l.read();
                if let Some(place) = l.place && place != t.place {
                    t.place = place;
                    if place == 0 { t.game = 0; } else if let Ok(g) = c.web.game(place) { t.game = g.id; c.send(Event::Game(g, false)); }
                }
            }
            true
        });
        let changed = { // keep what was added or closed while we looked
            let mut now = c.tracks.lock().unwrap();
            let n = now.len();
            *now = now.iter().filter_map(|t| tracks.iter().find(|x| x.tracker == t.tracker).cloned().or_else(|| (now_ms() - t.started < 8_000).then(|| t.clone()))).collect();
            n != now.len()
        };
        if changed { c.save_tracks(); }
        let l: Vec<_> = c.tracks.lock().unwrap().iter().map(|t| (t.account, t.game, t.started / 1000, t.mb / 16 * 16)).collect();
        let now = (l, all.iter().filter(|p| p.window.is_some()).count());
        if now != last { last.clone_from(&now); c.send(Event::Windows(now.0, now.1)); }
        if c.over.load(Relaxed) { return; }
        std::thread::sleep(c.pace);
    }
}
