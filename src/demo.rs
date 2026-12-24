//! Made-up accounts and games for the tests and pictures of the interface. Not part of the finished app.
use crate::{pic::Pic, sound::Kind, state::*};

#[derive(Clone, Copy, PartialEq)]
pub enum Demo { Normal, Empty, Many }

thread_local! { static FACES: [Option<Pic>; 8] = [
    &include_bytes!("../assets/demo/av/0.png")[..], include_bytes!("../assets/demo/av/1.png"), include_bytes!("../assets/demo/av/2.png"), include_bytes!("../assets/demo/av/3.png"),
    include_bytes!("../assets/demo/av/4.png"), include_bytes!("../assets/demo/av/5.png"), include_bytes!("../assets/demo/av/6.png"), include_bytes!("../assets/demo/av/7.png"),
].map(Pic::read); }

pub fn state(demo: Demo) -> State {
    const H: i64 = 3600;
    const D: i64 = 24 * H;
    let now = unix();
    let mut accounts: Vec<Account> = [
        ("My main", "example_main", "Main", 2 * H), ("Second", "example_second", "Main", 2 * H), ("Farm 1", "example_farm1", "Farm", 26 * H),
        ("Farm 2", "example_farm2", "Farm", 26 * H), ("Farm 3", "example_farm3", "Farm", 26 * H), ("Trading", "example_trading", "Trading", 5 * D),
        ("Old account", "example_old", "Trading", 41 * D), ("Test", "example_test", "", 0),
    ].into_iter().enumerate().map(|(i, (name, user, group, used))| Account {
        id: i as u64 + 1, name: name.into(), user: user.into(), group: group.into(), out: i == 6, used: if used == 0 { 0 } else { now - used }, checked: now, pic: FACES.with(|f| f[i].clone()),
    }).collect();
    if demo == Demo::Many { for i in 9..=60u64 { accounts.push(Account {
        id: i, name: if i == 20 { "An account with an unusually long nickname".into() } else { format!("Farm {}", i - 5) }, user: format!("example_farm{i}"),
        group: "Farm".into(), out: i % 17 == 0, used: now - i as i64 * H, checked: now, pic: FACES.with(|f| f[i as usize % 8].clone()) }); } }
    // covers belong to the makers of the games, so they are only here if somebody put them there
    let pic = |id: u64| std::fs::read(format!("{}/assets/demo/{id}.png", env!("CARGO_MANIFEST_DIR"))).ok().and_then(|b| Pic::read(&b));
    let mut games: Vec<Game> = [
        (2753915549, "Blox Fruits", 412_300, true, 2 * H, vec![1, 2, 3, 4], pic(2753915549)),
        (920587237, "Adopt Me!", 187_400, true, 26 * H, vec![3, 4, 5], pic(920587237)),
        (4924922222, "Brookhaven RP", 503_800, true, 3 * D, vec![1, 2], pic(4924922222)),
        (6516141723, "DOORS", 44_100, true, 4 * D, vec![1], pic(6516141723)),
        (606849621, "Jailbreak", 21_900, true, 9 * D, vec![1, 6], pic(606849621)),
        (189707, "Natural Disaster Survival", 12_800, false, 12 * D, vec![1, 2], pic(189707)),
        (13822889, "Lumber Tycoon 2", 5_400, false, 20 * D, vec![6], pic(13822889)),
        (8737602449, "PLS DONATE", 30_200, false, 0, vec![], pic(8737602449)),
        (6284583030, "Pet Simulator X", 3_900, false, 0, vec![], pic(6284583030)),
    ].into_iter().map(|(id, name, playing, fav, t, squad, pic)| Game { id, name: name.into(), playing, fav, popular: true, played: if t == 0 { 0 } else { now - t }, squad, pic }).collect();
    let empty = demo == Demo::Empty;
    if empty { accounts.clear(); for g in &mut games { g.fav = false; g.played = 0; g.squad.clear(); } }
    let mut s = State::empty();
    (s.accounts, s.games) = (accounts, games);
    if !empty {
        s.groups = ["Main", "Farm", "Trading"].map(String::from).to_vec();
        s.clients = vec![Client { account: 6, game: 606849621, since: now - 47 * 60, mb: 1180 }];
        s.chosen = [1, 2, 3].into();
        s.open = 1;
    }
    s
}

/// Made-up servers with the made-up faces.
pub fn servers(s: &mut State) {
    let v = &mut s.servers;
    let mut list: Vec<_> = (0..80u32).map(|i| crate::web::Server {
        id: format!("server {i}"), max: 50, playing: 50u32.saturating_sub(i * i / 90 + i % 3).max(1), ping: 38 + i * 37 % 140, tokens: (0..5).map(|n| format!("{}", (i * 3 + n * 5) % 8)).collect(),
    }).filter(|x| !v.order.1 || x.playing < x.max).collect();
    if v.order.0 { list.reverse(); }
    for i in 0..8 { v.faces.insert(i.to_string(), FACES.with(|f| f[i].clone())); }
    v.pages.insert(v.order, Page { list, next: None, done: true });
}

/// Made-up friends.
pub fn friends(s: &mut State) {
    use crate::web::{Friend, Kind::*, Presence};
    let names = ["Benny", "Coral", "Dex", "Echo", "Fable", "Gizmo", "Hazel", "Indigo", "Juno", "Kiwi", "Lumi", "Milo", "Nova", "Opal", "Pixel", "Quill", "Rusty", "Sunny", "Tango", "Violet"];
    let games = [606849621, 606849621, 6516141723, 2753915549, 4924922222];
    s.friends.list = names.iter().enumerate().map(|(i, n)| {
        let game = games.get(i).copied().unwrap_or(0);
        let server = if i == 4 || game == 0 { String::new() } else if i == 0 { "server 1".into() } else { format!("friend server {i}") };
        Friend { id: 900 + i as u64, user: format!("example_{}", n.to_lowercase()), name: (*n).into(), at: Presence { kind: match i { 0..5 => Playing, 9 => Studio, 5..11 => Online, _ => Offline }, place: game, game, server } }
    }).collect();
    s.friends.pics = (0..names.len()).filter_map(|i| Some((900 + i as u64, FACES.with(|f| f[(i * 3 + 1) % 8].clone())?))).collect();
    (s.friends.loaded, s.friends.seen) = (true, Some(s.now));
}

/// Moves the pretend launch, sign-in and search forward.
pub fn tick(s: &mut State) {
    let now = s.now;
    s.asked = s.find_game.trim().into();
    let mut next = None;
    if let Some(l) = &mut s.launch && l.over.is_none() && now >= l.next { l.next = now + 1.1; next = Some((l.ids[l.done], l.game)); }
    if let Some((id, game)) = next {
        s.up(id, game, unix());
        s.open = s.clients.len();
        if let Some(c) = s.clients.last_mut() { c.mb = 900 + (id as u32 * 137) % 500; }
        let l = s.launch.as_mut().unwrap();
        if l.done == l.ids.len() { l.over = Some(now); s.sound(Kind::Done); }
    }
    if let Some(Dialog::Add { again, group, paste, text, busy: Some(t) }) = &s.dialog && now >= *t + if *paste { 0.8 } else { 1.8 } {
        let (again, group, n) = (*again, group.clone(), if *paste { read_cookies(text).0.len() } else { 1 });
        s.dialog = None;
        if let Some(a) = again.and_then(|id| s.accounts.iter_mut().find(|a| a.id == id)) {
            a.out = false; let n = a.name.clone(); s.toast(format!("{n} is signed in again"), None);
        } else {
            for _ in 0..n {
                let id = 1000 + s.accounts.len() as u64;
                let user = format!("{}{}", ["example_a", "example_b", "example_c"][id as usize % 3], id % 90);
                s.accounts.push(Account { id, name: user.clone(), user, group: group.clone(), pic: FACES.with(|f| f[id as usize % 8].clone()), ..Account::default() });
            }
            s.toast(format!("Added {}", many(n, "account")), None);
        }
    }
}
