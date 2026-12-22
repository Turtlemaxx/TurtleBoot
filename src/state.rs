//! Everything the app knows, and every action it can do.
//! Without a backend all actions only pretend. That is what the tests of the interface use.
use crate::{engine::{Backend, Event, Order}, launch::{Job, Target}, pic::Pic, sound::{self, Kind, Style}, store::{Saved, SavedGame}, web::{Fail, Info, Server}, win};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeSet, HashMap}, time::{SystemTime, UNIX_EPOCH}};
pub use crate::launch::{place_id, read_link};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Home, Accounts, Games, Settings }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum HomePage { Overview, Running, Recent }
#[derive(Clone, PartialEq, Debug)]
pub enum Filter { All, SignedOut, Group(String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SetPage { General, Launching, Privacy, About }

/// `id` is the Roblox user id, `name` the nickname in this app.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account { pub id: u64, pub name: String, pub user: String, pub group: String, pub out: bool, pub used: i64, pub checked: i64, #[serde(skip)] pub pic: Option<Pic> }
/// `id` is the start place of the game.
#[derive(Clone, Default)]
pub struct Game { pub id: u64, pub name: String, pub playing: u32, pub fav: bool, pub popular: bool, pub played: i64, pub squad: Vec<u64>, pub pic: Option<Pic> }
#[derive(Clone)]
pub struct Client { pub account: u64, pub game: u64, pub since: i64, pub mb: u32 }
/// Game 0 is not known yet, for example behind a private server link.
#[derive(Clone)]
pub struct Launch { pub game: u64, pub ids: Vec<u64>, pub done: usize, pub bad: Vec<u64>, pub why: Option<Fail>, pub next: f64, pub over: Option<f64> }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub autostart: bool, pub tray: bool, pub calm: bool,
    pub sounds: bool, pub volume: u32, pub click: Style,
    pub multi: bool, pub same_server: bool, pub delay: u32, pub launcher: bool,
}
impl Default for Settings {
    fn default() -> Self { Self { autostart: false, tray: true, calm: false, sounds: true, volume: 40, click: Style::Soft, multi: true, same_server: true, delay: 4, launcher: true } }
}

#[derive(Clone)]
pub struct Before { accounts: Vec<Account>, groups: Vec<String>, clients: Vec<Client>, chosen: BTreeSet<u64> }

#[derive(Clone)]
pub enum Dialog {
    Add { again: Option<u64>, group: String, paste: bool, text: String, busy: Option<f64> },
    Edit { id: u64, name: String, group: String },
    Group { old: Option<String>, name: String },
    Remove(Vec<u64>),
    LogOut(Vec<u64>),
    Join { text: String },
    /// Public servers of a game. The text is a private server link or a server id.
    Servers { game: u64, text: String },
}
/// The server list that is open. Every order keeps its pages, because Roblox allows only a few requests a minute.
#[derive(Default)]
pub struct Servers {
    pub game: u64, pub order: Order, pub pages: HashMap<Order, Page>, pub busy: Vec<Order>, /// When Roblox lets us ask again.
    pub again: Option<f64>, pub fail: Option<Fail>,
    /// Pictures of players by token. No picture yet, or never, if empty.
    pub faces: HashMap<String, Option<Pic>>, want: Vec<String>, asked: f64,
}
#[derive(Default)]
pub struct Page { pub list: Vec<Server>, pub next: Option<String>, pub done: bool }

#[derive(Clone)]
pub enum Act {
    Tab(Tab), Home(HomePage), Filter(Filter), Set(SetPage), Side(bool),
    Choose(Vec<u64>, bool), Only(Vec<u64>),
    Launch { game: u64, ids: Option<Vec<u64>>, to: Target }, Stop,
    Close(Vec<u64>), Show(u64), Fav(u64, bool),
    Ask(Dialog), Remove(Vec<u64>), LogOut(Vec<u64>), Restore(Box<Before>), DropGroup(String), FindGame(Vec<u64>), /// All Roblox windows, also those the app did not start.
    CloseAll, Sort,
    /// Starts what the Add dialog asks for: sign-in window, or these cookies.
    SignIn, Paste(Vec<String>), StopSignIn,
    /// Server list: another order, the next page, everything new, pictures of these players.
    Order(Order), MoreServers, NewServers, Faces(Vec<String>),
}

pub struct Item { pub icon: char, pub text: String, pub danger: bool, pub act: Act, pub game: Option<u64>, pub line: bool }
pub fn item(icon: char, text: impl Into<String>, act: Act) -> Item { Item { icon, text: text.into(), danger: false, act, game: None, line: false } }
impl Item {
    pub fn danger(mut self) -> Self { self.danger = true; self }
    pub fn line(mut self) -> Self { self.line = true; self }
    pub fn game(mut self, id: u64) -> Self { self.game = Some(id); self }
}
/// `right`: x is the right edge of the menu. `top`: where it ends when it has to open upwards.
pub struct Menu { pub items: Vec<Item>, pub x: f32, pub y: f32, pub right: bool, pub top: f32, pub open: bool, pub fresh: bool }
pub struct Toast { pub id: u64, pub text: String, pub act: Option<Act>, pub born: f64, pub until: f64 }

pub struct State {
    pub tab: Tab, pub home: HomePage, pub filter: Filter, pub set: SetPage, pub side: bool,
    pub accounts: Vec<Account>, pub groups: Vec<String>, pub games: Vec<Game>, pub clients: Vec<Client>, /// Roblox windows in all, also those the app did not start.
    pub open: usize,
    pub chosen: BTreeSet<u64>, pub launch: Option<Launch>, pub nudge: f64,
    pub toasts: Vec<Toast>, pub dialog: Option<Dialog>, pub menu: Option<Menu>,
    pub find_game: String, pub find_account: String, pub last_row: Option<u64>,
    /// Games Roblox found for `asked`. `typed` is when the search text last changed.
    pub found: Vec<Game>, pub asked: String, pub typed: f64, pub looking: bool, pub no_net: bool, pub servers: Servers,
    pub settings: Settings, pub now: f64, pub back: Option<Backend>,
    added: Vec<u64>, bin: bool, autostart: bool, saved: f64, next_toast: u64,
}

pub fn unix() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
pub fn many(n: usize, word: &str) -> String { format!("{n} {word}{}", if n == 1 { "" } else { "s" }) }
pub fn ago(t: i64) -> String {
    if t == 0 { return "Never used".into(); }
    let m = (unix() - t) / 60;
    match m { ..1 => "Just now".into(), 1..60 => format!("{m} min ago"), 60..1440 => format!("{} h ago", m / 60), 1440..2880 => "Yesterday".into(), _ => format!("{} days ago", m / 1440) }
}
pub fn uptime(t: i64) -> String { let s = (unix() - t).max(0); format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
pub fn short(n: u32) -> String { if n >= 10_000 { format!("{}K", n / 1000) } else if n >= 1000 { format!("{:.1}K", n as f32 / 1000.0) } else { n.to_string() } }

/// The cookies in a pasted text and how many lines have none. Understands bare cookies, `.ROBLOSECURITY=…` and `name:password:cookie`.
pub fn read_cookies(text: &str) -> (Vec<String>, usize) {
    let (mut l, mut bad) = (vec![], 0);
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let from = line.find("_|WARNING:-DO-NOT-SHARE-THIS.").or_else(|| line.find(".ROBLOSECURITY=").map(|i| i + 15)).unwrap_or(0);
        let c = line[from..].split([';', ' ', '"', '\t']).next().unwrap_or_default();
        if c.len() >= 100 && c.is_ascii() { if !l.iter().any(|x| x == c) { l.push(c.to_owned()); } } else { bad += 1; }
    }
    (l, bad)
}

impl State {
    pub fn empty() -> Self {
        Self {
            tab: Tab::Home, home: HomePage::Overview, filter: Filter::All, set: SetPage::General, side: true,
            accounts: vec![], groups: vec![], games: vec![], clients: vec![], open: 0, chosen: BTreeSet::new(), launch: None, nudge: -9.0,
            toasts: vec![], dialog: None, menu: None, find_game: String::new(), find_account: String::new(), last_row: None,
            found: vec![], asked: String::new(), typed: 0.0, looking: false, no_net: false, servers: Servers::default(),
            settings: Settings::default(), now: 0.0, back: None, added: vec![], bin: false, autostart: false, saved: 0.0, next_toast: 0,
        }
    }
    /// The real app: loads what was saved and starts watching.
    pub fn open(back: Backend, saved: (Saved, bool), say: Vec<String>) -> Self {
        let mut s = Self::empty();
        let (v, broken) = saved;
        s.autostart = v.settings.autostart;
        (s.settings, s.groups, s.accounts, s.chosen) = (v.settings, v.groups, v.accounts, v.chosen.into_iter().collect());
        s.games = v.games.into_iter().map(|g| Game { id: g.id, name: g.name, fav: g.fav, played: g.played, squad: g.squad, ..Game::default() }).collect();
        for a in &mut s.accounts { a.out |= !back.core.vault.has(a.id); }
        for t in say { s.toast(t, None); }
        if broken { s.toast("The saved settings could not be read", None); }
        back.faces(s.accounts.iter().map(|a| a.id).collect());
        back.covers(s.games.iter().map(|g| g.id).collect());
        back.check(s.accounts.iter().filter(|a| !a.out && unix() - a.checked > 12 * 3600).map(|a| a.id).collect());
        back.core.several.store(s.settings.multi, std::sync::atomic::Ordering::Relaxed);
        if s.autostart { win::autostart(true); } // the app may have been moved
        back.popular();
        back.watch();
        s.back = Some(back);
        s
    }
    fn to_save(&self) -> Saved {
        Saved {
            settings: self.settings.clone(), groups: self.groups.clone(), accounts: self.accounts.clone(), chosen: self.chosen.iter().copied().collect(),
            games: self.games.iter().filter(|g| g.fav || g.played > 0).map(|g| SavedGame { id: g.id, name: g.name.clone(), fav: g.fav, played: g.played, squad: g.squad.clone() }).collect(),
        }
    }
    pub fn save(&mut self) {
        if self.back.is_none() { return; }
        if self.settings.autostart != self.autostart {
            if !win::autostart(self.settings.autostart) { self.settings.autostart = self.autostart; self.toast("Windows did not allow that", None); }
            self.autostart = self.settings.autostart;
        }
        let v = self.to_save();
        self.back.as_ref().unwrap().core.several.store(self.settings.multi, std::sync::atomic::Ordering::Relaxed);
        if !self.back.as_mut().unwrap().save(&v) && self.toasts.is_empty() { self.toast("Could not save. Is the disk full?", None); }
        self.saved = self.now;
    }

    pub fn account(&self, id: u64) -> Option<&Account> { self.accounts.iter().find(|a| a.id == id) }
    pub fn game(&self, id: u64) -> Option<&Game> { self.games.iter().chain(&self.found).find(|g| g.id == id) }
    pub fn client(&self, id: u64) -> Option<&Client> { self.clients.iter().find(|c| c.account == id) }
    /// Name of the game a window is in.
    pub fn place(&self, game: u64) -> &str { if game == 0 { "Roblox menu" } else { self.game(game).map_or("a game", |g| &g.name) } }
    pub fn ready(&self) -> Vec<u64> { self.accounts.iter().filter(|a| !a.out).map(|a| a.id).collect() }
    /// Chosen accounts that are signed in, in list order.
    pub fn team(&self) -> Vec<u64> { self.accounts.iter().filter(|a| !a.out && self.chosen.contains(&a.id)).map(|a| a.id).collect() }
    pub fn recent(&self) -> Vec<&Game> { let mut l: Vec<_> = self.games.iter().filter(|g| g.played > 0).collect(); l.sort_by_key(|g| -g.played); l }
    pub fn who(&self, ids: &[u64]) -> String { match ids { [one] => self.account(*one).map_or("account".into(), |a| a.name.clone()), _ => many(ids.len(), "account") } }
    pub fn busy(&self) -> bool { self.launch.as_ref().is_some_and(|l| l.over.is_none()) }

    pub fn sound(&self, k: Kind) { if self.settings.sounds && self.settings.volume > 0 { sound::play(k, self.settings.click, self.settings.volume); } }
    pub fn toast(&mut self, text: impl Into<String>, act: Option<Act>) {
        self.next_toast += 1;
        let text = text.into();
        let until = self.now + if act.is_some() { 7.0 } else { 3.5 + text.len() as f64 * 0.025 };
        self.toasts.push(Toast { id: self.next_toast, text, act, born: self.now, until });
        if self.toasts.len() > 3 { self.toasts.remove(0); }
    }
    fn before(&self) -> Box<Before> { Box::new(Before { accounts: self.accounts.clone(), groups: self.groups.clone(), clients: self.clients.clone(), chosen: self.chosen.clone() }) }

    /// Moves a game from the search results into the list, or adds an unknown one.
    fn keep_game(&mut self, id: u64) -> &mut Game {
        let at = self.games.iter().position(|g| g.id == id).unwrap_or_else(|| {
            let g = self.found.iter().find(|g| g.id == id).cloned().unwrap_or(Game { id, name: format!("Place {id}"), ..Game::default() });
            self.games.push(g); self.games.len() - 1
        });
        &mut self.games[at]
    }
    fn learn(&mut self, i: Info, popular: bool) {
        let new = self.game(i.id).is_none_or(|g| g.pic.is_none());
        let g = self.keep_game(i.id);
        (g.name, g.playing) = (i.name, i.playing);
        g.popular |= popular;
        if new && !popular && let Some(b) = &self.back { b.covers(vec![i.id]); }
    }

    pub fn act(&mut self, a: Act) {
        match a {
            Act::Tab(t) => self.tab = t,
            Act::Home(p) => { self.tab = Tab::Home; self.home = p; }
            Act::Filter(f) => { self.tab = Tab::Accounts; self.filter = f; }
            Act::Set(p) => { self.tab = Tab::Settings; self.set = p; }
            Act::Side(on) => self.side = on,
            Act::Choose(ids, on) => for id in ids { if on { self.chosen.insert(id); } else { self.chosen.remove(&id); } },
            Act::Only(ids) => self.chosen = ids.into_iter().collect(),
            Act::Launch { game, ids, to } => self.start(game, ids, to),
            Act::Stop => if let Some(l) = self.launch.take() {
                if let Some(b) = &self.back { b.stop(); }
                let n = l.done - l.bad.len();
                self.toast(if n > 0 { format!("Stopped. {} already in the game.", many(n, "account")) } else { "Stopped.".into() }, None);
            },
            Act::Close(ids) => {
                self.clients.retain(|c| !ids.contains(&c.account));
                self.toast(format!("Closed {}", many(ids.len(), "window")), None);
                if let Some(b) = &self.back { b.close(ids); }
            }
            Act::CloseAll => {
                self.launch = None; self.clients.clear();
                if let Some(b) = &self.back { b.close_all(); } else { self.open = 0; self.toast("Closed all Roblox windows", None); }
            }
            Act::Sort => if let Some(b) = &self.back { b.sort(self.accounts.iter().map(|a| a.id).collect()); } else { self.toast("Sorted the windows", None); },
            Act::Show(id) => if let Some(b) = &self.back { b.show(id); },
            Act::Fav(id, on) => self.keep_game(id).fav = on,
            Act::Ask(d) => {
                if let Dialog::Servers { game, .. } = d { self.servers = Servers { game, order: self.servers.order, ..Servers::default() }; self.load_servers(); }
                self.dialog = Some(d);
            }
            Act::Order(o) => { self.servers.order = o; self.servers.fail = None; if self.servers.pages.get(&o).is_none_or(|p| !p.done) { self.load_servers(); } }
            Act::MoreServers => { self.servers.fail = None; self.load_servers(); }
            Act::NewServers => { self.servers.pages.clear(); self.servers.fail = None; self.load_servers(); }
            Act::Faces(l) => for t in l { if self.servers.faces.insert(t.clone(), None).is_none() { self.servers.want.push(t); } },
            Act::Remove(ids) => {
                let (b, n) = (self.before(), self.who(&ids));
                self.accounts.retain(|a| !ids.contains(&a.id)); self.clients.retain(|c| !ids.contains(&c.account)); self.chosen.retain(|i| !ids.contains(i));
                if let Some(b) = &self.back { b.core.vault.remove(&ids); self.bin = true; }
                self.toast(format!("Removed {n}"), Some(Act::Restore(b)));
            }
            Act::LogOut(ids) => {
                if let Some(b) = &self.back { let n = self.who(&ids); b.log_out(ids); return self.toast(format!("Logging out {n}…"), None); }
                self.logged_out(&ids);
            }
            Act::DropGroup(g) => {
                let b = self.before();
                self.groups.retain(|x| *x != g); for a in &mut self.accounts { if a.group == g { a.group.clear(); } }
                self.filter = Filter::All;
                self.toast(format!("Deleted group {g}, its accounts stay"), Some(Act::Restore(b)));
            }
            Act::Restore(b) => {
                let new: Vec<Account> = self.accounts.iter().filter(|a| !b.accounts.iter().any(|x| x.id == a.id)).cloned().collect();
                self.accounts = b.accounts; self.accounts.extend(new);
                self.groups = b.groups; self.chosen = b.chosen;
                match &self.back { Some(back) => back.core.vault.undo(&self.accounts.iter().map(|a| a.id).collect::<Vec<_>>()), None => self.clients = b.clients }
            }
            Act::FindGame(ids) => { self.chosen = ids.into_iter().collect(); self.tab = Tab::Games; }
            Act::SignIn => { self.added.clear(); if let Some(b) = &self.back { b.sign_in(); } }
            Act::Paste(l) => { self.added.clear(); if let Some(b) = &self.back { b.paste(l); } }
            Act::StopSignIn => if let Some(b) = &self.back { b.cancel_sign_in(); },
        }
    }
    /// Gets the first or the next page of servers, as one of the accounts that would join.
    fn load_servers(&mut self) {
        let who = self.team().first().or(self.ready().first()).copied();
        let v = &mut self.servers;
        if v.busy.contains(&v.order) || v.again.is_some() { return; }
        let p = v.pages.entry(v.order).or_default();
        if p.done && p.next.is_none() { return; }
        let from = p.next.clone();
        match &self.back {
            Some(b) => { v.busy.push(v.order); b.servers(who, v.game, v.order, from); }
            None => { #[cfg(debug_assertions)] crate::demo::servers(self); }
        }
    }
    /// Which accounts are in which server right now.
    pub fn here(&self) -> HashMap<String, Vec<u64>> {
        let mut m: HashMap<String, Vec<u64>> = HashMap::new();
        match &self.back {
            Some(b) => for t in b.core.tracks.lock().unwrap().iter() { if let Some(l) = t.log.as_ref().filter(|l| !l.server.is_empty()) { m.entry(l.server.clone()).or_default().push(t.account); } },
            None => for c in self.clients.iter().filter(|c| c.game == self.servers.game) { m.entry("server 1".into()).or_default().push(c.account); },
        }
        m
    }
    fn logged_out(&mut self, ids: &[u64]) {
        if ids.is_empty() { return; }
        for a in &mut self.accounts { if ids.contains(&a.id) { a.out = true; } }
        self.clients.retain(|c| !ids.contains(&c.account)); self.chosen.retain(|i| !ids.contains(i));
        let n = self.who(ids); self.toast(format!("Logged out {n}"), None);
    }

    fn start(&mut self, game: u64, ids: Option<Vec<u64>>, mut to: Target) {
        let mut ids = match ids { Some(l) => l.into_iter().filter(|i| self.account(*i).is_some_and(|a| !a.out)).collect(), None => self.team() };
        if ids.is_empty() { self.nudge = self.now; self.side = true; self.tab = Tab::Games; return; }
        if self.busy() { return self.toast("Wait until this start is done, or stop it.", None); }
        if !self.settings.multi && ids.len() > 1 { ids.truncate(1); self.toast("Only the first one starts. Turn on several windows in Settings.", None); }
        let squad = ids.clone();
        if to == Target::Any {
            // whoever plays this already stays there
            let there: Vec<u64> = ids.iter().copied().filter(|i| self.client(*i).is_some_and(|c| c.game == game)).collect();
            ids.retain(|i| !there.contains(i));
            if ids.is_empty() { let n = self.who(&there); let p = self.place(game).to_owned(); return self.toast(format!("{n} already in {p}"), None); }
            if let Some(b) = self.back.as_ref().filter(|_| self.settings.same_server) {
                let server = b.core.tracks.lock().unwrap().iter().filter(|t| there.contains(&t.account)).find_map(|t| t.log.as_ref().map(|l| l.server.clone()).filter(|s| !s.is_empty()));
                if let Some(s) = server { to = Target::Server(s); }
            }
        }
        if let Target::Server(v) = &to && let Some(there) = self.here().get(v) {
            ids.retain(|i| !there.contains(i));
            if ids.is_empty() { let n = self.who(&squad); return self.toast(format!("{n} already in this server"), None); }
        }
        if game != 0 { let g = self.keep_game(game); g.played = unix(); g.squad = squad; }
        self.launch = Some(Launch { game, ids: ids.clone(), done: 0, bad: vec![], why: None, next: self.now + 0.9, over: None });
        let Some(b) = &mut self.back else { return };
        b.core.several.store(self.settings.multi, std::sync::atomic::Ordering::Relaxed);
        let how = b.launcher.clone().filter(|_| self.settings.launcher).map(|l| l.1).or_else(crate::launch::roblox);
        let Some(how) = how else { self.launch = None; return self.toast("Roblox is not installed on this PC", None) };
        b.launch(Job { ids, place: game, to, same: self.settings.same_server, several: self.settings.multi, pause: self.settings.delay as u64, how });
    }

    /// One account of the running launch is through, well or not.
    fn through(&mut self, id: u64) { if let Some(l) = &mut self.launch && l.ids.iter().position(|i| *i == id).is_some_and(|n| n >= l.done) { l.done += 1; } }
    pub(crate) fn up(&mut self, id: u64, game: u64, since: i64) {
        self.clients.retain(|c| c.account != id);
        self.clients.push(Client { account: id, game, since, mb: 0 });
        if let Some(a) = self.accounts.iter_mut().find(|a| a.id == id) { a.used = unix(); }
        self.through(id);
    }
    fn event(&mut self, e: Event) {
        let known = |s: &Self, id| s.accounts.iter().position(|a| a.id == id);
        match e {
            Event::Game(g, launched) => {
                let id = g.id;
                self.learn(g, false);
                if launched && let Some(l) = &mut self.launch { 
                    let (old, ids) = (std::mem::replace(&mut l.game, id), l.ids.clone());
                    let g = self.keep_game(id);
                    g.played = unix();
                    if old != id { g.squad = ids; self.games.retain(|g| g.id != old || g.fav); } // the link named a part of the game
                }
            }
            Event::Popular(l) => {
                let ids: Vec<u64> = l.iter().map(|g| g.id).collect();
                for g in l { self.learn(g, true); }
                if let Some(b) = &self.back { b.covers(ids); }
            }
            Event::Found(q, r) => if q == self.asked {
                self.looking = false;
                self.no_net = r == Err(Fail::Offline);
                self.found = r.unwrap_or_default().into_iter().map(|i| {
                    let old = self.game(i.id).cloned().unwrap_or_default();
                    Game { id: i.id, name: i.name, playing: i.playing, ..old }
                }).collect();
                if let Some(b) = &self.back { b.covers(self.found.iter().filter(|g| g.pic.is_none()).map(|g| g.id).collect()); }
            },
            Event::Face(id, p) => if let Some(i) = known(self, id) { self.accounts[i].pic = Some(p); },
            Event::Cover(id, p) => for g in self.games.iter_mut().chain(&mut self.found).filter(|g| g.id == id) { g.pic = Some(p.clone()); },
            Event::Up(id, game, since) => if known(self, id).is_some() { self.up(id, game, since); },
            Event::Missed(id, f) => {
                if f == Fail::SignedOut && let Some(i) = known(self, id) { self.accounts[i].out = true; self.chosen.remove(&id); }
                self.through(id);
                match &mut self.launch { Some(l) => { l.bad.push(id); l.why = Some(f); } None => self.toast(f.to_string(), None) }
            }
            Event::Launched => if let Some(l) = &mut self.launch {
                l.over = Some(self.now);
                let (all, bad, why) = (l.ids.len(), l.bad.clone(), l.why.take());
                if bad.len() < all { self.sound(Kind::Done); } else { self.launch = None; }
                if let Some(f) = why { let n = self.who(&bad); self.toast(format!("{n} did not start. {f}."), None); }
            },
            Event::Windows(l, open) => { self.open = open; self.clients = l.into_iter().filter(|w| known(self, w.0).is_some()).map(|(account, game, since, mb)| Client { account, game, since, mb }).collect(); }
            Event::Added(a) => {
                self.added.push(a.id);
                match known(self, a.id) {
                    Some(i) => { let x = &mut self.accounts[i]; x.out = false; x.user = a.user; x.checked = unix(); }
                    None => {
                        let group = if let Some(Dialog::Add { group, .. }) = &self.dialog { group.clone() } else { String::new() };
                        self.accounts.push(Account { id: a.id, name: a.name, user: a.user, group, checked: unix(), ..Account::default() });
                    }
                }
            }
            Event::AddDone(bad, why) => {
                let again = if let Some(Dialog::Add { again, .. }) = &self.dialog { *again } else { None };
                let ids = std::mem::take(&mut self.added);
                let n = self.who(&ids);
                if ids.is_empty() { if let Some(Dialog::Add { busy, .. }) = &mut self.dialog { *busy = None; } }
                else {
                    if matches!(self.dialog, Some(Dialog::Add { .. })) { self.dialog = None; }
                    self.toast(match again { Some(id) if ids == [id] => format!("{n} is signed in again"), Some(_) => format!("That was {n}, another account"), None => format!("Added {n}") }, None);
                }
                if let Some(f) = why.filter(|_| bad > 0) { self.toast(if f == Fail::SignedOut { format!("Roblox refused {}. Expired or copied wrong.", many(bad, "cookie")) } else { format!("{f}.") }, None); }
            }
            Event::SignInClosed => if let Some(Dialog::Add { busy, .. }) = &mut self.dialog { *busy = None; },
            Event::Checked(id, ok) => if let Some(i) = known(self, id) { let a = &mut self.accounts[i]; a.out = !ok; a.checked = unix(); if !ok { self.chosen.remove(&id); } },
            Event::LoggedOut(done, bad) => {
                self.logged_out(&done);
                if let Some((id, f)) = bad.first() { let n = if bad.len() == 1 { self.who(&[*id]) } else { many(bad.len(), "account") }; self.toast(format!("{n} could not be logged out. {f}."), None); }
            }
            Event::Servers(game, order, from, r) => if game == self.servers.game {
                let v = &mut self.servers;
                v.busy.retain(|o| *o != order);
                match r {
                    Ok((l, next)) => {
                        let p = v.pages.entry(order).or_default();
                        if p.next != from || (from.is_none() && p.done) { return; } // an old answer
                        for x in l { if !p.list.iter().any(|o| o.id == x.id) { p.list.push(x); } }
                        (p.next, p.done, v.fail) = (next, true, None);
                    }
                    Err(Fail::Busy(s)) => v.again = Some(self.now + s as f64),
                    Err(f) => v.fail = Some(f),
                }
            },
            Event::TokenFace(t, p) => if let Some(f) = self.servers.faces.get_mut(&t) { *f = Some(p); },
            Event::Say(t) => self.toast(t, None),
        }
    }

    /// Takes in what happened since the last frame. True while something is still going on.
    pub fn tick(&mut self, now: f64) -> bool {
        self.now = now;
        self.toasts.retain(|t| now < t.until + 0.2);
        if self.launch.as_ref().and_then(|l| l.over).is_some_and(|t| now > t + 3.0) { self.launch = None; }
        if self.back.is_some() {
            for e in self.back.as_ref().unwrap().events() { self.event(e); }
            self.search();
            self.watch_servers();
            if self.bin && !self.toasts.iter().any(|t| t.act.is_some()) { self.bin = false; self.back.as_ref().unwrap().core.vault.empty_bin(); }
            if now - self.saved > 1.0 { self.save(); }
        } else {
            #[cfg(debug_assertions)]
            crate::demo::tick(self);
        }
        self.launch.is_some() || !self.toasts.is_empty() || matches!(self.dialog, Some(Dialog::Add { busy: Some(_), .. })) || self.find_game.trim() != self.asked
            || matches!(self.dialog, Some(Dialog::Servers { .. })) && (self.servers.again.is_some() || !self.servers.want.is_empty())
    }
    fn watch_servers(&mut self) {
        let open = matches!(self.dialog, Some(Dialog::Servers { .. }));
        if self.servers.again.is_some_and(|t| self.now >= t) {
            self.servers.again = None;
            if open && self.servers.pages.get(&self.servers.order).is_none_or(|p| !p.done) { self.load_servers(); }
        }
        // collects for a moment while scrolling, so many pictures go into one request
        if open && !self.servers.want.is_empty() && self.now - self.servers.asked > 0.3 {
            self.servers.asked = self.now;
            let n = self.servers.want.len().min(100);
            let l = self.servers.want.drain(..n).collect();
            self.back.as_ref().unwrap().token_faces(l);
        }
    }
    /// Asks Roblox once typing pauses for a moment.
    fn search(&mut self) {
        let q = self.find_game.trim();
        if q == self.asked || self.now - self.typed < 0.35 { return; }
        self.asked = q.to_owned();
        self.looking = !q.is_empty();
        if q.is_empty() { self.found.clear(); return; }
        let b = self.back.as_ref().unwrap();
        match read_link(q, None) {
            Some((0, _)) => self.looking = false,
            Some((id, _)) => b.look_up(id, self.asked.clone()),
            None => b.search(self.asked.clone()),
        }
    }
}
