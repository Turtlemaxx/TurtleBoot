//! The working parts, against a local stand-in for Roblox and its servers. No account, no real Roblox.
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, Mutex, MutexGuard}, time::{Duration, Instant}};
use tb::{engine::Backend, launch::*, sort::{self, Tile}, state::*, store::{self, Vault}, web, win};

fn cookie(id: u64, n: u32) -> String { format!("_|WARNING:-DO-NOT-SHARE-THIS.|_{id}.{n}.{}", "A".repeat(120)) }
type Valid = Arc<Mutex<HashMap<u64, u32>>>; // user -> number of the cookie that works
const PLACE: u64 = 5000;
fn uuid(n: u32) -> String { format!("00000000-0000-4000-8000-{n:012}") }

/// Behaves like roblox.com where it matters: token on first refusal, renewed cookies, signed-out accounts.
fn server(valid: Valid) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    std::thread::spawn(move || for s in l.incoming().flatten() {
        let (valid, seen) = (valid.clone(), seen.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut head, mut line) = (String::new(), String::new());
            while r.read_line(&mut line).unwrap_or(0) > 2 { head += &line; line.clear(); }
            let get = |k: &str| head.lines().find_map(|l| l.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(k)).map(|x| x.1.trim().to_owned())).unwrap_or_default();
            let mut body = vec![0; get("content-length").parse().unwrap_or(0)];
            r.read_exact(&mut body).unwrap();
            let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
            let c: Vec<u64> = get("cookie").rsplit("|_").next().unwrap_or_default().split('.').take(2).filter_map(|p| p.parse().ok()).collect();
            let who = (c.len() == 2 && valid.lock().unwrap().get(&c[0]) == Some(&(c[1] as u32))).then(|| c[0]);
            let (mut status, mut more, mut out, mut raw) = (200, String::new(), "{}".to_owned(), None);
            let first = |k: &str| { let mut l = seen.lock().unwrap(); let new = !l.iter().any(|x| x == k); l.push(k.into()); new };
            let post = head.starts_with("POST");
            match path.as_str() {
                "/thumbnails.roblox.com/v1/batch" => {
                    assert!(c.is_empty(), "a cookie went to the pictures");
                    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    let l: Vec<_> = v.as_array().unwrap().iter().map(|x| {
                        let t = x["token"].as_str().unwrap();
                        let state = if t == "GONE" { "Error" } else if t == "LATE" && first("late") { "Pending" } else { "Completed" };
                        serde_json::json!({ "requestId": x["requestId"], "state": state, "imageUrl": (state == "Completed").then(|| format!("https://tr.rbxcdn.com/{t}")) })
                    }).collect();
                    out = serde_json::json!({ "data": l }).to_string();
                }
                p if p.starts_with("/tr.rbxcdn.com/") => raw = Some(include_bytes!("../assets/demo/av/0.png").to_vec()),
                p if p.contains("/servers/Public") => {
                    let tokens = if who.is_some() { r#"["A","LATE","GONE"]"# } else { "[]" };
                    let one = |n: u32| format!(r#"{{"id":"{}","maxPlayers":10,"playing":{},"playerTokens":{tokens},"players":[],"fps":59.9,"ping":{}}}"#, uuid(n), 11 - n, 40 + n);
                    if !c.is_empty() && who.is_none() { status = 401; }
                    else if p.contains("sortOrder=Asc&excludeFullGames=true") { out = format!(r#"{{"nextPageCursor":null,"data":[{}]}}"#, one(9)); }
                    else if !p.contains("cursor=") { out = format!(r#"{{"nextPageCursor":"a+b=","data":[{},{},{}]}}"#, one(1), one(2), one(3)); }
                    else if first("page 2") { status = 429; more = "retry-after: 1\r\nx-ratelimit-reset: 2\r\n".into(); }
                    else { assert!(p.ends_with("cursor=a%2Bb%3D"), "{p}"); out = format!(r#"{{"nextPageCursor":null,"data":[{},{}]}}"#, one(3), one(4)); }
                }
                _ if post && who.is_none() => status = 401,
                _ if post && get("x-csrf-token") != "tok" => { status = 403; more = "x-csrf-token: tok\r\n".into(); }
                "/users.roblox.com/v1/users/authenticated" => match who {
                    Some(id) => {
                        out = format!(r#"{{"id":{id},"name":"user{id}","displayName":"User {id}"}}"#);
                        if id == 77 && c[1] == 1 { valid.lock().unwrap().insert(77, 2); more = format!("set-cookie: other=1\r\nset-cookie: .ROBLOSECURITY={}; domain=.roblox.com; path=/; HttpOnly\r\n", cookie(77, 2)); }
                    }
                    None => status = 401,
                },
                "/auth.roblox.com/v1/authentication-ticket" => more = format!("rbx-authentication-ticket: ticket-{}\r\n", who.unwrap()),
                "/auth.roblox.com/v2/logout" => { valid.lock().unwrap().remove(&who.unwrap()); }
                "/apis.roblox.com/sharelinks/v1/resolve-link" => { assert!(String::from_utf8_lossy(&body).contains("abc123")); out = format!(r#"{{"privateServerInviteData":{{"placeId":{PLACE},"linkCode":"999"}}}}"#); }
                p if p.ends_with("/universe") => out = r#"{"universeId":9}"#.into(),
                p if p.starts_with("/games.roblox.com/v1/games") => out = format!(r#"{{"data":[{{"rootPlaceId":{PLACE},"name":"Test 🎄 Game","playing":12}}]}}"#),
                p if p.contains("omni-search") => out = r#"{"searchResults":[{"contentGroupType":"Game","contents":[{"rootPlaceId":6000,"name":"Found","playerCount":3}]}]}"#.into(),
                _ => {}
            }
            let out = raw.unwrap_or(out.into_bytes());
            _ = write!(&s, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n{more}\r\n", out.len());
            _ = (&s).write_all(&out);
        });
    });
    base
}

struct Kit { s: State, dir: PathBuf, t: Instant, valid: Valid, _one: MutexGuard<'static, ()> }
fn fake() -> PathBuf { std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().join("examples/fake_roblox.exe") }
fn kit(name: &str, users: &[u64]) -> Kit {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("turtleboot-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    unsafe { std::env::set_var("TB_FAKE_LOGS", dir.join("logs")); }
    let valid: Valid = Arc::new(Mutex::new(users.iter().map(|u| (*u, 1)).collect()));
    let names = Names { exe: "fake_roblox.exe".into(), locks: vec!["TBTEST_singletonEvent".into(), "TBTEST_singletonMutex".into()], logs: dir.join("logs") };
    let (mut back, say) = Backend::new(&dir, names, Some(server(valid.clone())), || {});
    back.launcher = Some(("Fake".into(), Starter::Direct(fake())));
    let mut s = State::open(back, Backend::load(&dir), say);
    s.settings.delay = 0;
    Kit { s, dir, t: Instant::now(), valid, _one: one }
}
impl Kit {
    fn until(&mut self, what: &str, f: impl Fn(&State) -> bool) {
        let t = Instant::now();
        while !f(&self.s) { assert!(t.elapsed().as_secs() < 25, "never happened: {what}; messages: {:?}", self.s.toasts.iter().map(|t| &t.text).collect::<Vec<_>>()); self.s.tick(self.t.elapsed().as_secs_f64()); std::thread::sleep(Duration::from_millis(20)); }
    }
    fn wait(&mut self, ms: u64) { let t = Instant::now(); while t.elapsed().as_millis() < ms as u128 { self.s.tick(self.t.elapsed().as_secs_f64()); std::thread::sleep(Duration::from_millis(20)); } }
    fn add(&mut self, ids: &[u64]) { let n = self.s.accounts.len() + ids.len(); self.s.act(Act::Paste(ids.iter().map(|i| cookie(*i, 1)).collect())); self.until("accounts added", |s| s.accounts.len() == n); self.wait(100); }
    fn servers(&self) -> Vec<String> { self.s.back.as_ref().unwrap().core.tracks.lock().unwrap().iter().map(|t| t.log.as_ref().map(|l| l.server.clone()).unwrap_or_default()).collect() }
}
impl Drop for Kit { fn drop(&mut self) { for p in win::processes("fake_roblox.exe") { win::end(p.pid, p.started); } _ = std::fs::remove_dir_all(&self.dir); } }
fn tray() -> Child {
    let mut c = Command::new(fake()).arg("--launch-to-tray").stdout(Stdio::piped()).spawn().unwrap();
    BufReader::new(c.stdout.take().unwrap()).read_line(&mut String::new()).unwrap(); c
}

#[test] fn sign_ins_are_locked_on_disk() {
    let dir = std::env::temp_dir().join(format!("turtleboot-vault-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (v, _) = Vault::open(&dir);
    assert!(v.set(5, "my secret cookie") && v.set(6, "other"));
    let raw = std::fs::read_to_string(dir.join("signins.json")).unwrap();
    assert!(!raw.contains("secret") && !raw.contains("7365637265"), "readable on disk");
    v.remove(&[5]); assert!(!std::fs::read_to_string(dir.join("signins.json")).unwrap().contains("\"5\""));
    v.undo(&[5]);
    let (v, _) = Vault::open(&dir);
    assert_eq!(v.get(5).as_deref(), Some("my secret cookie"));
    v.renew(5, "wrong old one", "new"); assert_eq!(v.get(5).as_deref(), Some("my secret cookie"));
    std::fs::write(dir.join("signins.json"), "{ half a fi").unwrap();
    let (v, broken) = Vault::open(&dir);
    assert!(broken && v.get(5).is_none() && dir.join("signins.broken").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test] fn cookies_are_checked_renewed_and_saved() {
    let mut k = kit("paste", &[11, 77]);
    let (l, bad) = read_cookies(&format!("{}\nname:pass:{}\n{}\nhello", cookie(11, 1), cookie(77, 1), cookie(99, 1)));
    assert_eq!((l.len(), bad), (3, 1));
    k.s.act(Act::Paste(l));
    k.until("two accounts and one refusal", |s| s.accounts.len() == 2 && s.toasts.iter().any(|t| t.text.contains("refused 1 cookie")));
    let b = k.s.back.as_ref().unwrap();
    assert_eq!(b.core.vault.get(77), Some(cookie(77, 2)), "the renewed cookie was not kept");
    assert!(b.core.web.check(77).is_ok());
    k.s.accounts[0].name = "Nick".into(); k.s.save();
    let (saved, _) = Backend::load(&k.dir);
    assert_eq!((saved.accounts[0].name.as_str(), saved.accounts.len()), ("Nick", 2));
    assert!(!std::fs::read_to_string(k.dir.join("turtleboot.json")).unwrap().contains("WARNING"));
    // removing and undoing keeps the sign-in
    k.s.act(Act::Remove(vec![11])); assert!(!k.s.back.as_ref().unwrap().core.vault.has(11));
    let undo = k.s.toasts.last().unwrap().act.clone().unwrap(); k.s.act(undo);
    assert!(k.s.back.as_ref().unwrap().core.vault.has(11) && k.s.accounts.len() == 2);
}
#[test] fn one_press_starts_all_in_the_same_server() {
    let mut k = kit("launch", &[1, 2, 3]);
    k.add(&[1, 2, 3]);
    let mut tray = tray(); // would swallow every launch
    k.s.act(Act::Launch { game: PLACE, ids: Some(vec![1, 2, 3]), to: Target::Any });
    k.until("the start is done", |s| s.launch.as_ref().is_none_or(|l| l.over.is_some()));
    k.until("all logs are read", |s| s.back.as_ref().unwrap().core.tracks.lock().unwrap().iter().all(|t| t.log.as_ref().is_some_and(|l| !l.server.is_empty())));
    k.wait(800);
    assert!(tray.try_wait().unwrap().is_some(), "the tray process is still there");
    assert_eq!(win::processes("fake_roblox.exe").len(), 3, "a window was closed by the next one");
    let l = k.servers(); assert!(l.len() == 3 && l.iter().all(|s| *s == l[0]), "different servers: {l:?}");
    assert_eq!(k.s.clients.iter().filter(|c| c.game == PLACE).count(), 3);
    assert_eq!(k.s.game(PLACE).unwrap().name, "Test Game");
    // pressing the game again leaves them alone
    k.s.act(Act::Launch { game: PLACE, ids: Some(vec![1, 2]), to: Target::Any }); assert!(!k.s.busy());
    // after a restart of the app the windows are still known
    let (t, _) = store::load::<Vec<Track>>(&k.dir.join("windows.json")); assert_eq!(t.len(), 3);
    k.s.act(Act::Close(vec![2])); k.until("one is closed", |_| win::processes("fake_roblox.exe").len() == 2);
    for p in win::processes("fake_roblox.exe") { win::end(p.pid, p.started); }
    k.until("closed windows are noticed", |s| s.clients.is_empty());
}
/// Shows that the stand-in really has the lock, so the test above means something.
#[test] fn without_the_trick_only_one_window_survives() {
    let mut k = kit("lock", &[1, 2]);
    k.add(&[1, 2]);
    k.s.settings.multi = false;
    for id in [1, 2] { k.s.act(Act::Launch { game: PLACE, ids: Some(vec![id]), to: Target::Any }); k.until("started", |s| !s.busy()); }
    k.wait(500);
    assert_eq!(win::processes("fake_roblox.exe").len(), 1, "both windows are open");
}
#[test] fn a_signed_out_account_does_not_stop_the_others() {
    let mut k = kit("out", &[1, 2, 3]);
    k.add(&[1, 2, 3]); k.valid.lock().unwrap().remove(&1);
    k.s.act(Act::Launch { game: PLACE, ids: None, to: Target::Any }); assert!(!k.s.busy()); // nobody selected
    k.s.act(Act::Launch { game: 0, ids: Some(vec![2, 1, 3]), to: Target::Share("abc123".into(), "Server".into()) });
    k.until("the start is done", |s| s.launch.as_ref().is_none_or(|l| l.over.is_some()));
    assert!(k.s.account(1).unwrap().out && !k.s.account(2).unwrap().out);
    assert_eq!(k.s.clients.len(), 2); assert_eq!(k.s.game(PLACE).unwrap().squad, [2, 1, 3]);
    assert!(win::processes("fake_roblox.exe").iter().all(|p| p.line.as_ref().unwrap().contains("linkCode%3D999")));
}
#[test] fn stop_and_log_out() {
    let mut k = kit("logout", &[1, 2]);
    k.add(&[1, 2]);
    k.s.settings.delay = 20;
    k.s.act(Act::Launch { game: PLACE, ids: Some(vec![1, 2]), to: Target::Any });
    k.until("the first one is in", |s| s.clients.len() == 1);
    k.s.act(Act::Stop); k.wait(600); assert_eq!(win::processes("fake_roblox.exe").len(), 1);
    k.s.act(Act::LogOut(vec![1]));
    k.until("logged out", |s| s.account(1).unwrap().out);
    assert!(!k.valid.lock().unwrap().contains_key(&1), "the session at Roblox still works");
    assert!(win::processes("fake_roblox.exe").is_empty() && !k.s.back.as_ref().unwrap().core.vault.has(1));
}
const AWAY: Tile = Tile { x: -6000, y: 0, w: 1920, h: 1032 };
fn places() -> Vec<Tile> { win::processes("fake_roblox.exe").iter().filter_map(|p| Some(win::frame(p.window?)?.1)).collect() }
fn inside(t: &Tile, a: &Tile) -> bool { t.x >= a.x - 3 && t.y >= a.y - 3 && t.x + t.w <= a.x + a.w + 3 && t.y + t.h <= a.y + a.h + 3 }
fn meet(a: &Tile, b: &Tile) -> bool { a.x + 3 < b.x + b.w && b.x + 3 < a.x + a.w && a.y + 3 < b.y + b.h && b.y + 3 < a.y + a.h }
fn seven(k: &mut Kit) {
    k.add(&[1, 2, 3, 4, 5, 6, 7]);
    k.s.act(Act::Launch { game: PLACE, ids: Some((1..=7).collect()), to: Target::Any });
    k.until("the start is done", |s| s.launch.as_ref().is_none_or(|l| l.over.is_some()));
    k.s.back.as_mut().unwrap().area = Some(AWAY);
}
#[test] fn sorts_all_windows_and_closes_them() {
    #[link(name = "user32")] unsafe extern "system" { fn SetProcessDpiAwarenessContext(c: isize) -> i32; }
    unsafe { SetProcessDpiAwarenessContext(-4); }
    let mut k = kit("sort", &[1, 2, 3, 4, 5, 6, 7]);
    seven(&mut k);
    k.s.act(Act::Sort);
    k.until("sorted", |s| s.toasts.iter().any(|t| t.text == "Sorted 7 windows"));
    let l = places(); println!("{l:?}");
    assert!(l.len() == 7 && l.iter().all(|t| inside(t, &AWAY) && t.w < 800), "{l:?}");
    for (i, a) in l.iter().enumerate() { for b in &l[i + 1..] { assert!(!meet(a, b), "{a:?} covers {b:?}"); } }
    // the first account of the list is at the top left
    let first = k.s.back.as_ref().unwrap().core.tracks.lock().unwrap().iter().find(|t| t.account == 1).unwrap().window.unwrap();
    let t = win::frame(first).unwrap().1; assert!((t.x - AWAY.x).abs() < 4 && (t.y - AWAY.y).abs() < 4, "{t:?}");
    // one that the app did not start, and one waiting in the tray
    let mut other = Command::new(fake()).arg("roblox-player:other+gameinfo:ticket-9+x").spawn().unwrap();
    k.until("eight are open", |s| s.open == 8);
    let mut tray = tray();
    k.s.act(Act::CloseAll);
    k.until("all closed", |s| s.toasts.iter().any(|t| t.text == "Closed 8 Roblox windows"));
    assert!(win::processes("fake_roblox.exe").is_empty() && other.try_wait().unwrap().is_some() && tray.try_wait().unwrap().is_some());
    k.until("the list is empty", |s| s.open == 0 && s.clients.is_empty());
    k.s.act(Act::Sort); k.until("nothing to sort", |s| s.toasts.iter().any(|t| t.text == "No Roblox windows are open"));
}
#[test] fn windows_that_stay_big_overlap_but_stay_on_the_screen() {
    let mut k = kit("stubborn", &[1, 2, 3, 4, 5, 6, 7]);
    unsafe { std::env::set_var("TB_FAKE_STUBBORN", "1"); }
    seven(&mut k);
    k.s.act(Act::Sort);
    k.until("sorted", |s| s.toasts.iter().any(|t| t.text.starts_with("Sorted 7 windows. They overlap")));
    unsafe { std::env::remove_var("TB_FAKE_STUBBORN"); }
    let l = places(); println!("{l:?}");
    assert!(l.len() == 7 && l.iter().all(|t| inside(t, &AWAY)), "{l:?}");
    for (i, a) in l.iter().enumerate() { assert!(l[i + 1..].iter().all(|b| (a.x, a.y) != (b.x, b.y)), "hidden behind another"); }
}
#[test] fn close_all_stops_a_running_start() {
    let mut k = kit("closestart", &[1, 2, 3]);
    k.add(&[1, 2, 3]);
    k.s.act(Act::Launch { game: PLACE, ids: Some(vec![1, 2, 3]), to: Target::Any });
    k.until("the first is open", |s| s.clients.len() == 1);
    k.s.act(Act::CloseAll); k.wait(2500);
    assert!(win::processes("fake_roblox.exe").is_empty() && k.s.launch.is_none());
}
#[test] fn tiles_fill_the_screen() {
    for area in [AWAY, Tile { x: 0, y: 0, w: 2560, h: 1392 }, Tile { x: 1920, y: -300, w: 1080, h: 1880 }, Tile { x: 0, y: 0, w: 3440, h: 1392 }] {
        for n in 1..=40 {
            let l = sort::tiles(area, n);
            assert_eq!(l.len(), n);
            assert_eq!(l.iter().map(|t| t.w as i64 * t.h as i64).sum::<i64>(), area.w as i64 * area.h as i64, "gaps with {n}");
            for (i, a) in l.iter().enumerate() { assert!(a.x >= area.x && a.y >= area.y && a.x + a.w <= area.x + area.w && a.y + a.h <= area.y + area.h && !l[i + 1..].iter().any(|b| meet(a, b))); }
            assert!(sort::overlap(area, n, (800, 600)).iter().all(|t| inside(t, &area)));
        }
    }
    for n in [2, 3, 4, 5, 6, 8, 10] { println!("{n}: {:?}", sort::tiles(AWAY, n).iter().map(|t| (t.x - AWAY.x, t.y, t.w, t.h)).collect::<Vec<_>>()); }
}
#[test] fn lists_servers_and_joins_one() {
    let mut k = kit("servers", &[1, 2]);
    k.add(&[1, 2]);
    let ask = || Act::Ask(Dialog::Servers { game: PLACE, text: String::new() });
    let ids = |s: &State| s.servers.pages.get(&s.servers.order).map(|p| p.list.iter().map(|x| x.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
    k.s.act(ask());
    k.until("the first page", |s| ids(s).len() == 3);
    let x = k.s.servers.pages[&(false, false)].list[0].clone();
    assert_eq!((x.playing, x.max, x.ping, x.tokens.len()), (10, 10, 41, 3));
    // pictures: one is late, one never comes
    k.s.act(Act::Faces(x.tokens));
    k.until("the pictures", |s| s.servers.faces.values().flatten().count() == 2);
    assert!(k.s.servers.faces["GONE"].is_none());
    // Roblox wants a break first, then the next page comes without doubles
    k.s.act(Act::MoreServers); k.until("the break", |s| s.servers.again.is_some());
    k.s.act(Act::MoreServers); assert!(k.s.servers.busy.is_empty(), "asked again during the break");
    k.until("the break is over", |s| s.servers.again.is_none());
    k.s.act(Act::MoreServers); k.until("the second page", |s| ids(s).len() == 4);
    k.s.act(Act::MoreServers); assert!(k.s.servers.busy.is_empty(), "there is no third page");
    // another order, and back without asking again
    k.s.act(Act::Order((true, true))); k.until("the other order", |s| ids(s) == [uuid(9)]);
    k.s.act(Act::Order((false, false))); assert!(k.s.servers.busy.is_empty() && ids(&k.s).len() == 4);
    k.s.act(Act::NewServers); k.until("fresh ones", |s| ids(s).len() == 3);
    // both go exactly there, and pressing it again changes nothing
    k.s.act(Act::Only(vec![1, 2]));
    let go = || Act::Launch { game: PLACE, ids: None, to: Target::Server(uuid(2)) };
    k.s.act(go());
    k.until("the start is done", |s| s.launch.as_ref().is_none_or(|l| l.over.is_some()));
    k.until("both are in this server", |s| s.here().get(&uuid(2)).is_some_and(|l| l.len() == 2));
    k.until("the bar is gone", |s| s.launch.is_none());
    k.s.act(go()); assert!(k.s.launch.is_none() && k.s.toasts.iter().any(|t| t.text == "2 accounts already in this server"));
    // a dead sign-in still shows the list, just without players
    k.valid.lock().unwrap().clear();
    k.s.act(ask()); k.until("the list without players", |s| ids(s).len() == 3);
    assert!(k.s.servers.pages[&(false, false)].list[0].tokens.is_empty());
}
#[test] fn search_finds_games() {
    let mut k = kit("search", &[]);
    k.s.find_game = "found".into(); k.until("a result", |s| s.found.len() == 1 && s.found[0].id == 6000);
    k.s.find_game = "https://www.roblox.com/games/5001/x".into(); k.until("the game of the link", |s| s.found.first().is_some_and(|g| g.id == PLACE));
}
#[test] fn links() {
    let id = "0f35a2af-1111-4222-8333-444455556666";
    for (text, game, want) in [
        ("https://www.roblox.com/games/6516141723/DOORS", None, Some((6516141723, Target::Any))),
        ("6516141723", None, Some((6516141723, Target::Any))),
        ("https://www.roblox.com/games/12/x?privateServerLinkCode=0123456789", None, Some((12, Target::Private("0123456789".into())))),
        ("https://www.roblox.com/share?code=AbC123&type=Server", None, Some((0, Target::Share("AbC123".into(), "Server".into())))),
        ("roblox://experiences/start?placeId=12&gameInstanceId=0f35a2af-1111-4222-8333-444455556666", None, Some((12, Target::Server(id.into())))),
        (id, Some(12), Some((12, Target::Server(id.into())))), (id, None, None), ("doors", None, None), ("", Some(12), None),
    ] { assert_eq!(read_link(text, game), want, "{text}"); }
    assert_eq!(split_command(r#""C:\A b\T.exe" "%1""#), Some((r"C:\A b\T.exe".into(), r#""%1""#.into())));
    assert_eq!(split_command(r#""C:\B.exe" -player "%1""#).unwrap().1, r#"-player "%1""#);
    assert_eq!(web::clean("🎄 DOORS 👁️ [NEW🔥]"), "DOORS [NEW]");
    let mut l = Log::default();
    l.line(&format!("x [FLog::Output] ! Joining game '{id}' place 12 at 1.2.3.4")); assert_eq!((l.place, l.server.as_str()), (Some(12), id));
    l.line("x [FLog::SingleSurfaceApp] leaveUGCGameInternal"); assert_eq!(l.place, Some(0));
}
/// Real addresses of Roblox that need no account: cargo test --test real -- --ignored
#[test] #[ignore] fn live_addresses() {
    let dir = std::env::temp_dir().join(format!("turtleboot-live-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    let w = web::Web::new(Vault::open(&dir).0);
    let p = w.popular().unwrap(); println!("popular {} {:?}", p.len(), &p[..3]); assert!(p.len() > 10);
    let s = w.search("doors").unwrap(); println!("search {} {:?}", s.len(), &s[..2]); assert!(s.iter().any(|g| g.id == 6516141723));
    assert_eq!(w.game(6516141723).unwrap().id, 6516141723);
    let c = w.pictures(false, &[6516141723]); assert!(tb::pic::Pic::read(&w.download(&c[0].1).unwrap()).is_some());
    let f = w.pictures(true, &[1]); assert!(tb::pic::Pic::read(&w.download(&f[0].1).unwrap()).is_some());
    let (l, next) = w.servers(None, 2753915549, false, true, None).unwrap(); println!("servers {} {:?} {:?}", l.len(), l[0], next.is_some());
    assert!(l.len() > 20 && next.is_some() && l.iter().all(|x| x.max > 0 && x.playing <= x.max && x.id.len() == 36));
    assert!(w.token_faces(&["ABCDEF0123456789ABCDEF0123456789".into()]).is_empty());
    assert_eq!(w.whose(&cookie(1, 1)).err(), Some(web::Fail::SignedOut));
    std::fs::remove_dir_all(dir).unwrap();
}
