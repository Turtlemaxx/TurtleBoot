//! The part behind the interface: jobs on their own threads that report back with events.
use crate::{export::{self, Entry, Key}, launch::{self, Job, Names, Track}, pic::Pic, sort::Tile, store::{self, Vault}, web::{Fail, Friend, Info, Presence, Server, Web}, win};
use std::{collections::HashMap, fs, io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, Command, Stdio}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{self, Receiver, Sender}}, time::Duration};

/// How the server list is ordered: fewest players first, without full ones.
pub type Order = (bool, bool);
pub struct Added { pub id: u64, pub user: String, pub name: String, /// Nickname and group, when it comes from an export file.
    pub was: Option<(String, String)> }
pub enum Event {
    /// A game, and whether it is the one that is being launched.
    Game(Info, bool),
    Popular(Vec<Info>), Found(String, Result<Vec<Info>, Fail>),
    Face(u64, Pic), Cover(u64, Pic),
    /// A page of public servers: game, order, where the page started, servers and where the next page starts.
    Servers(u64, Order, Option<String>, Result<(Vec<Server>, Option<String>), Fail>), TokenFace(String, Pic),
    /// One account opened its window: account, game, since.
    Up(u64, u64, i64),
    Missed(u64, Fail), Launched,
    /// Every window right now: account, game, since, MB. And how many Roblox windows there are in all.
    Windows(Vec<(u64, u64, i64, u32)>, usize),
    /// Friends of an account, and where they are now with the games they play.
    Friends(u64, Result<Vec<Friend>, Fail>), Presence(u64, Result<(Vec<(u64, Presence)>, Vec<Info>), Fail>),
    Added(Added), /// Sign-in or paste is done: how many were refused, and why the last one was.
    AddDone(usize, Option<Fail>), SignInClosed,
    /// The export password is set. The export is written. An export file could not be opened.
    Password(bool), Exported(Result<usize, String>), NoImport(String),
    Checked(u64, bool), LoggedOut(Vec<u64>, Vec<(u64, Fail)>), Say(String),
}

pub struct Core {
    pub web: Web, pub vault: Vault, pub names: Names, pub tracks: Mutex<Vec<Track>>, pub several: AtomicBool, pub over: AtomicBool,
    /// How long a window may take to show up, and how often to look.
    pub patience: Duration, pub pace: Duration, /// Time a new window gets to finish starting before anything touches it.
    pub settle: Duration,
    dir: PathBuf, tx: Mutex<Sender<Event>>, wake: Box<dyn Fn() + Send + Sync>,
}
impl Core {
    pub fn send(&self, e: Event) { _ = self.tx.lock().unwrap().send(e); (self.wake)(); }
    pub fn save_tracks(&self) { if let Ok(v) = serde_json::to_vec(&*self.tracks.lock().unwrap()) { _ = store::write(&self.dir.join("windows.json"), &v); } }
    /// Closes the windows of these accounts.
    pub fn close(&self, ids: &[u64]) {
        let mut gone = vec![];
        self.tracks.lock().unwrap().retain(|t| { let hit = ids.contains(&t.account); if hit { gone.push((t.pid, t.started)); } !hit });
        if gone.is_empty() { return; }
        for (pid, since) in gone { win::end(pid, since); }
        self.save_tracks();
    }
    /// Ends every Roblox on this PC, no matter who started it.
    pub fn close_all(&self) {
        self.tracks.lock().unwrap().clear();
        self.save_tracks();
        let (mut closed, mut left) = (0, 0);
        for _ in 0..3 { // a start that was just stopped may still bring up a window
            let l = win::processes(&self.names.exe);
            if l.is_empty() && closed > 0 { break; }
            left = 0;
            std::thread::scope(|s| {
                let jobs: Vec<_> = l.iter().map(|p| s.spawn(|| (p.window.is_some(), win::end(p.pid, p.started)))).collect();
                for (window, ok) in jobs.into_iter().filter_map(|j| j.join().ok()) { if ok { closed += usize::from(window); } else { left += 1; } }
            });
            std::thread::sleep(Duration::from_millis(400));
        }
        self.tracks.lock().unwrap().clear();
        self.save_tracks();
        self.send(Event::Say(if left > 0 { if crate::MAC { "Some Roblox windows did not close" } else { "Some Roblox windows run as administrator and stay open" }.into() } else if closed == 0 { "No Roblox windows are open".into() } else { format!("Closed {}", crate::state::many(closed, "Roblox window")) }));
    }
    /// Fits all Roblox windows on one screen: known accounts first in list order, then the others by age.
    pub fn sort(&self, order: &[u64], area: Tile) {
        let tracks = self.tracks.lock().unwrap().clone();
        let mut l: Vec<_> = win::processes(&self.names.exe).into_iter().filter_map(|p| {
            let at = tracks.iter().find(|t| t.pid == p.pid && t.started == p.started).and_then(|t| order.iter().position(|i| *i == t.account));
            Some((at.unwrap_or(usize::MAX), p.started, p.window?))
        }).collect();
        l.sort_unstable();
        let w: Vec<isize> = l.into_iter().map(|x| x.2).collect();
        self.send(Event::Say(match w.len() {
            0 => "No Roblox windows are open".into(),
            n => if win::arrange(&w, area) { format!("Sorted {}", crate::state::many(n, "window")) } else { format!("Sorted {}. They overlap because Roblox stops shrinking", crate::state::many(n, "window")) },
        }));
    }
    /// Pictures from the disk first, then fresh ones for what is missing or older than three days.
    fn pictures(&self, faces: bool, ids: Vec<u64>) {
        let file = |id: u64| self.dir.join("pictures").join(format!("{}{id}.png", if faces { "face" } else { "game" }));
        let send = |id, p| self.send(if faces { Event::Face(id, p) } else { Event::Cover(id, p) });
        let old: Vec<u64> = ids.into_iter().filter(|id| {
            let f = file(*id);
            let Some(p) = fs::read(&f).ok().and_then(|b| Pic::read(&b)) else { return true };
            send(*id, p);
            !fs::metadata(f).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() < 3 * 86400))
        }).collect();
        if old.is_empty() { return; }
        let l = self.web.pictures(faces, &old);
        // a few at a time, so a full page of covers is there quickly
        let next = Mutex::new(l.into_iter());
        std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
            let Some((id, url)) = next.lock().unwrap().next() else { return };
            if let Some(b) = self.web.download(&url) && let Some(p) = Pic::read(&b) { _ = store::write(&file(id), &b); send(id, p); }
        }); });
    }
    /// Checks one cookie and keeps it if Roblox knows it.
    fn add(&self, cookie: &str, was: Option<(String, String)>) -> Result<(), Fail> {
        let m = self.web.whose(cookie)?;
        if !self.vault.set(m.id, &m.cookie) { return Err(Fail::Other("The sign-in could not be locked or saved".into())); }
        let id = m.id;
        self.send(Event::Added(Added { id, user: m.user, name: m.name, was }));
        self.pictures(true, vec![id]);
        Ok(())
    }
    #[allow(clippy::type_complexity)]
    fn add_all(&self, l: Vec<(String, Option<(String, String)>)>) {
        let (mut bad, mut why) = (0, None);
        for (n, (cookie, was)) in l.into_iter().enumerate() {
            if n > 0 { std::thread::sleep(Duration::from_millis(250)); }
            if let Err(f) = self.add(&cookie, was) { bad += 1; why = Some(f); }
        }
        self.send(Event::AddDone(bad, why));
    }
}

/// Open website windows by account. A number tells an old window from a new one of the same account.
type Sites = Arc<Mutex<HashMap<u64, (u32, ChildStdin)>>>;
pub struct Backend { pub core: Arc<Core>, sites: Sites, rx: Receiver<Event>, stop: Arc<AtomicBool>, window: Arc<Mutex<Option<Child>>>, dir: PathBuf, last: Vec<u8>, pub launcher: Option<(String, launch::Starter)>, /// Where windows get sorted. The screen of the app if empty.
    pub area: Option<Tile>, /// Handle of the app window.
    pub window_of_app: isize, /// This program, which also shows the website.
    pub app: PathBuf }

impl Backend {
    pub fn new(dir: &Path, names: Names, base: Option<String>, wake: impl Fn() + Send + Sync + 'static) -> (Self, Vec<String>) {
        _ = fs::create_dir_all(dir.join("pictures"));
        // website windows that were still open when the app ended last time
        for d in fs::read_dir(dir).into_iter().flatten().flatten().filter(|d| d.file_name().to_string_lossy().starts_with("web-")) { _ = fs::remove_dir_all(d.path()); }
        let mut say = vec![];
        let (vault, broken) = Vault::open(dir);
        if broken { say.push("The saved sign-ins could not be read. Sign in again.".into()); }
        let (tx, rx) = mpsc::channel();
        let (tracks, _) = store::load::<Vec<Track>>(&dir.join("windows.json"));
        let mut web = Web::new(vault.clone());
        let test = base.is_some();
        web.base = base;
        let core = Arc::new(Core {
            web, vault, names, tracks: Mutex::new(tracks), several: AtomicBool::new(true), over: AtomicBool::new(false),
            patience: Duration::from_secs(if test { 3 } else { 40 }), pace: Duration::from_millis(if test { 200 } else { 2000 }), settle: Duration::from_millis(if test { 300 } else { 5000 }),
            dir: dir.into(), tx: Mutex::new(tx), wake: Box::new(wake),
        });
        (Self { core, sites: Sites::default(), rx, stop: Arc::default(), window: Arc::default(), dir: dir.into(), last: vec![], launcher: launch::launcher(), area: None, window_of_app: 0, app: std::env::current_exe().unwrap_or_default() }, say)
    }
    pub fn job(&self, f: impl FnOnce(Arc<Core>) + Send + 'static) { let c = self.core.clone(); std::thread::spawn(move || f(c)); }
    pub fn watch(&self) { self.job(|c| launch::watch(&c)); }
    pub fn events(&self) -> Vec<Event> { self.rx.try_iter().collect() }

    /// Writes the app file, but only when something in it changed.
    pub fn save(&mut self, s: &store::Saved) -> bool {
        let Ok(v) = serde_json::to_vec_pretty(s) else { return false };
        if v == self.last { return true; }
        let ok = store::write(&self.dir.join("turtleboot.json"), &v).is_ok();
        if ok { self.last = v; }
        ok
    }
    pub fn load(dir: &Path) -> (store::Saved, bool) { store::load(&dir.join("turtleboot.json")) }

    pub fn launch(&mut self, j: Job) {
        self.stop = Arc::default();
        let stop = self.stop.clone();
        self.job(move |c| launch::run(&c, j, &stop));
    }
    pub fn stop(&self) { self.stop.store(true, Relaxed); }
    pub fn show(&self, id: u64) { if let Some(w) = self.core.tracks.lock().unwrap().iter().find(|t| t.account == id).and_then(|t| t.window) { win::show(w); } }
    pub fn close_all(&self) { self.stop(); self.job(|c| c.close_all()); }
    pub fn sort(&self, order: Vec<u64>) {
        if !win::may_sort() { return self.core.send(Event::Say("Allow TurtleBoot under Privacy & Security, Accessibility, then press it again".into())); }
        if let Some(a) = self.area.or_else(|| win::screen(self.window_of_app)) { self.job(move |c| c.sort(&order, a)); }
    }
    pub fn close(&self, ids: Vec<u64>) { self.job(move |c| c.close(&ids)); }

    /// Opens the Roblox page in its own small program and waits for the sign-in.
    pub fn sign_in(&self) {
        self.cancel_sign_in();
        let Ok(exe) = std::env::current_exe() else { return };
        let mut c = Command::new(exe);
        c.arg("--sign-in").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let Ok(mut child) = c.spawn() else { return self.core.send(Event::AddDone(1, Some(Fail::Other("The sign-in window did not open".into())))) };
        let Some(mut out) = child.stdout.take() else { return };
        *self.window.lock().unwrap() = Some(child);
        let slot = self.window.clone();
        self.job(move |c| {
            let mut cookie = String::new();
            _ = out.read_to_string(&mut cookie);
            if let Some(mut w) = slot.lock().unwrap().take() { _ = w.wait(); }
            match cookie.trim() {
                "" => c.send(Event::SignInClosed),
                "!" => c.send(Event::AddDone(1, Some(Fail::Other(if crate::MAC { "The sign-in window did not open" } else { "The sign-in window needs Microsoft WebView2" }.into())))),
                v => { let r = c.add(v, None).err(); c.send(Event::AddDone(usize::from(r.is_some()), r)); }
            }
        });
    }
    /// Opens the website as one account, or brings that window back to the front.
    pub fn website(&self, id: u64, name: &str) {
        let mut sites = self.sites.lock().unwrap();
        if let Some((pid, pipe)) = sites.get_mut(&id) { win::may_come_forward(*pid); if writeln!(pipe, "show").is_ok() { return; } }
        let bad = |f| self.core.send(Event::Say(format!("{f}.")));
        let Some(cookie) = self.core.vault.get(id) else { return bad(Fail::SignedOut) };
        let child = Command::new(&self.app).arg("--website").arg(id.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let gone = Fail::Other("The website window did not open".into());
        let Ok(mut child) = child else { return bad(gone) };
        let (Some(mut pipe), Some(out)) = (child.stdin.take(), child.stdout.take()) else { return bad(gone) };
        let pid = child.id();
        if writeln!(pipe, "{cookie}\n{}", name.replace(char::is_control, " ")).is_err() { return bad(gone); }
        sites.insert(id, (pid, pipe));
        let (all, dir) = (self.sites.clone(), self.dir.join(format!("web-{id}")));
        self.job(move |c| {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if l == "!" { c.send(Event::Say(if crate::MAC { "The website window did not open." } else { "The website window needs Microsoft WebView2." }.into())); continue; }
                // somebody may have signed in as another account in there, that one is not kept
                if let Some(old) = c.vault.get(id) && let Ok(m) = c.web.whose(&l) && m.id == id { c.vault.renew(id, &old, &m.cookie); }
            }
            _ = child.wait();
            { let mut s = all.lock().unwrap(); if s.get(&id).is_some_and(|x| x.0 == pid) { s.remove(&id); } }
            if c.vault.has(id) { match c.web.check(id) { Ok(()) => c.send(Event::Checked(id, true)), Err(Fail::SignedOut) => c.send(Event::Checked(id, false)), Err(_) => {} } }
            // the browser parts need a moment to let go of their files
            for _ in 0..240 { if all.lock().unwrap().contains_key(&id) || !dir.exists() || fs::remove_dir_all(&dir).is_ok() { break; } std::thread::sleep(Duration::from_millis(500)); }
        });
    }
    pub fn close_websites(&self, ids: &[u64]) { self.sites.lock().unwrap().retain(|i, _| !ids.contains(i)); }
    /// Loads the friends of an account, or only where the known ones are now.
    pub fn friends(&self, id: u64, known: Option<Vec<u64>>) {
        self.job(move |c| {
            let ids = match known {
                Some(l) => l,
                None => { let r = c.web.friends(id); let l = r.as_ref().map(|l| l.iter().map(|f| f.id).collect()); let l: Result<Vec<u64>, _> = l.map_err(|_| ()); c.send(Event::Friends(id, r)); let Ok(l) = l else { return }; l }
            };
            c.send(Event::Presence(id, c.web.presence(id, &ids)));
        });
    }
    pub fn cancel_sign_in(&self) { if let Some(w) = self.window.lock().unwrap().as_mut() { _ = w.kill(); } }
    pub fn paste(&self, cookies: Vec<String>) { self.job(move |c| c.add_all(cookies.into_iter().map(|k| (k, None)).collect())); }
    pub fn set_password(&self, password: String) { self.job(move |c| c.send(Event::Password(Key::new(&password).is_some_and(|k| c.vault.set_export_key(&k))))); }
    /// Writes these accounts into a file that only opens with the export password. The cookies are filled in here.
    pub fn export(&self, mut l: Vec<Entry>, file: PathBuf) {
        self.job(move |c| {
            l.retain_mut(|e| c.vault.get(e.id).is_some_and(|k| { e.cookie = k; true }));
            let r = c.vault.export_key().ok_or("Set the export password again.".to_owned()).and_then(|k| export::write(&k, &l).ok_or("The accounts could not be locked.".to_owned()))
                .and_then(|t| store::write(&file, t.as_bytes()).map_err(|e| format!("Could not write the file: {e}.")));
            c.send(Event::Exported(r.map(|()| l.len())));
        });
    }
    pub fn import(&self, file: PathBuf, password: String) {
        self.job(move |c| {
            let small = fs::metadata(&file).is_ok_and(|m| m.len() < 32 << 20);
            let r = if small { fs::read(&file).map_err(|_| "The file could not be read.") } else { Err("The file could not be read.") }.and_then(|b| export::read(&b, &password));
            match r {
                Ok(l) if l.is_empty() => c.send(Event::NoImport("There are no accounts in this file.".into())),
                Ok(l) => c.add_all(l.into_iter().map(|e| (e.cookie, Some((e.name, e.group)))).collect()),
                Err(t) => c.send(Event::NoImport(t.into())),
            }
        });
    }
    pub fn log_out(&self, ids: Vec<u64>) {
        self.job(move |c| {
            c.close(&ids);
            let (mut done, mut bad) = (vec![], vec![]);
            for id in ids { match c.web.log_out(id) { Ok(()) => { c.vault.forget(id); done.push(id); } Err(f) => bad.push((id, f)) } }
            c.send(Event::LoggedOut(done, bad));
        });
    }
    /// Quietly looks which sign-ins still work.
    pub fn check(&self, ids: Vec<u64>) {
        self.job(move |c| for id in ids {
            match c.web.check(id) { Ok(()) => c.send(Event::Checked(id, true)), Err(Fail::SignedOut) => c.send(Event::Checked(id, false)), Err(_) => {} }
            std::thread::sleep(Duration::from_millis(400));
        });
    }
    pub fn faces(&self, ids: Vec<u64>) { if !ids.is_empty() { self.job(move |c| c.pictures(true, ids)); } }
    pub fn covers(&self, ids: Vec<u64>) { if !ids.is_empty() { self.job(move |c| c.pictures(false, ids)); } }
    pub fn popular(&self) { self.job(|c| if let Ok(l) = c.web.popular() { c.send(Event::Popular(l)); }); }
    pub fn servers(&self, id: Option<u64>, game: u64, order: Order, from: Option<String>) {
        self.job(move |c| { let r = c.web.servers(id, game, order.0, order.1, from.as_deref()); c.send(Event::Servers(game, order, from, r)); });
    }
    pub fn token_faces(&self, tokens: Vec<String>) {
        self.job(move |c| {
            let next = Mutex::new(c.web.token_faces(&tokens).into_iter());
            std::thread::scope(|s| for _ in 0..6 { s.spawn(|| loop {
                let Some((t, url)) = next.lock().unwrap().next() else { return };
                if let Some(p) = c.web.download(&url).and_then(|b| Pic::read(&b)) { c.send(Event::TokenFace(t, p)); }
            }); });
        });
    }
    pub fn search(&self, q: String) { self.job(move |c| { let r = c.web.search(&q); c.send(Event::Found(q, r)); }); }
    pub fn look_up(&self, place: u64, q: String) { self.job(move |c| { let r = c.web.game(place).map(|g| vec![g]); c.send(Event::Found(q, r)); }); }
}
impl Drop for Backend { fn drop(&mut self) { self.core.over.store(true, Relaxed); self.cancel_sign_in(); self.sites.lock().unwrap().clear(); } }
