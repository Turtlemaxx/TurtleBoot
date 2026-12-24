//! Clicks through the real interface without opening a window. SHOTS=folder also saves pictures.
use tb::{app::App, demo::{self, Demo}, state::*, theme};
use egui_kittest::{Harness, kittest::Queryable};

type H = Harness<'static, App>;
fn open(demo: Demo, w: f32, h: f32) -> H {
    let mut x = Harness::builder().with_size([w, h]).with_max_steps(400).with_pixels_per_point(std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0)).with_step_dt(1.0 / 60.0).with_context_setup(theme::install)
        .wgpu().build_ui_state(|ui, app: &mut App| app.show(ui), App::new(demo::state(demo)));
    x.run_steps(30); x
}
fn shot(h: &mut H, name: &str) {
    if let Ok(d) = std::env::var("SHOTS") { h.render().unwrap().save(format!("{d}/{name}.png")).unwrap(); }
}
fn press(h: &mut H, name: &str) { h.get_by_label(name).click(); h.run_steps(40); }
fn acts(h: &mut H, a: Act) { h.state_mut().s.act(a); h.run_steps(40); }

#[test] fn pages() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    shot(&mut h, "home");
    for n in ["Running", "Recent Games"] { h.get_all_by_label(n).next().unwrap().click(); h.run_steps(40); shot(&mut h, n); }
    press(&mut h, "Accounts"); shot(&mut h, "accounts");
    press(&mut h, "Games"); shot(&mut h, "games");
    press(&mut h, "Settings"); shot(&mut h, "settings");
    for n in ["Launching", "Privacy", "About"] { press(&mut h, n); shot(&mut h, n); }
}
#[test] fn one_game_starts_everyone() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    press(&mut h, "Games");
    press(&mut h, "Farm 2");
    assert_eq!(h.state().s.team(), [1, 2, 3, 4]);
    press(&mut h, "Join DOORS");
    h.run_steps(60); shot(&mut h, "joining");
    h.run_steps(300);
    let l = h.state().s.clients.iter().filter(|c| c.game == 6516141723).count();
    assert_eq!(l, 4); shot(&mut h, "joined");
    h.run_steps(300); assert!(h.state().s.launch.is_none());
}
#[test] fn nobody_selected_starts_nothing() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    acts(&mut h, Act::Only(vec![])); press(&mut h, "Games"); press(&mut h, "Join DOORS");
    assert!(h.state().s.launch.is_none() && h.state().s.nudge > 0.0);
}
#[test] fn remove_and_undo() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    press(&mut h, "Accounts"); press(&mut h, "Remove"); shot(&mut h, "remove");
    assert_eq!(h.state().s.accounts.len(), 8);
    h.get_all_by_label("Remove").last().unwrap().click(); h.run_steps(40);
    assert_eq!(h.state().s.accounts.len(), 5); shot(&mut h, "undo");
    press(&mut h, "Undo"); assert_eq!(h.state().s.accounts.len(), 8);
}
#[test] fn menu_edit_and_log_out() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    press(&mut h, "Accounts"); press(&mut h, "Options · Trading"); shot(&mut h, "menu");
    press(&mut h, "Edit"); shot(&mut h, "edit");
    if let Some(Dialog::Edit { name, .. }) = &mut h.state_mut().s.dialog { *name = "Trader".into(); }
    press(&mut h, "Save"); assert_eq!(h.state().s.account(6).unwrap().name, "Trader");
    acts(&mut h, Act::Only(vec![])); press(&mut h, "Options · Trader"); press(&mut h, "Log out");
    h.get_all_by_label("Log out").last().unwrap().click(); h.run_steps(40);
    assert!(h.state().s.account(6).unwrap().out && h.state().s.clients.is_empty());
}
#[test] fn add_accounts() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    press(&mut h, "Add Account"); shot(&mut h, "add");
    press(&mut h, "Open sign-in window"); h.run_steps(120);
    assert_eq!(h.state().s.accounts.len(), 9);
    press(&mut h, "Add Account"); press(&mut h, "Paste cookies");
    if let Some(Dialog::Add { text, .. }) = &mut h.state_mut().s.dialog { *text = format!("_|WARNING:-DO-NOT-SHARE-THIS.1{0}\n_|WARNING:-DO-NOT-SHARE-THIS.2{0}\nnonsense", "A".repeat(99)); }
    h.run_steps(5); shot(&mut h, "paste");
    press(&mut h, "Add 2 accounts"); h.run_steps(60);
    assert_eq!(h.state().s.accounts.len(), 11); assert!(h.state().s.dialog.is_none());
}
#[test] fn sizes_and_empty() {
    let mut h = open(Demo::Empty, 1040.0, 640.0); shot(&mut h, "empty");
    press(&mut h, "Games"); shot(&mut h, "empty games");
    let mut h = open(Demo::Many, 860.0, 540.0); press(&mut h, "Accounts"); shot(&mut h, "many");
    press(&mut h, "Games"); acts(&mut h, Act::Only((1..=60).collect())); press(&mut h, "Join DOORS"); shot(&mut h, "many games");
    press(&mut h, "Hide sidebar"); shot(&mut h, "no side");
}
#[test] fn sort_and_close_all_buttons() {
    let mut h = open(Demo::Normal, 860.0, 540.0); shot(&mut h, "small home");
    press(&mut h, "Sort Windows"); assert!(h.state().s.toasts.iter().any(|t| t.text == "Sorted the windows"));
    acts(&mut h, Act::Home(HomePage::Running)); shot(&mut h, "running buttons");
    press(&mut h, "Sort windows"); press(&mut h, "Close all");
    assert!(h.state().s.clients.is_empty() && h.state().s.open == 0);
}
#[test] fn server_list() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    acts(&mut h, Act::Home(HomePage::Recent)); acts(&mut h, Act::Only(vec![1, 2, 3])); press(&mut h, "Options · Jailbreak"); press(&mut h, "Join a certain server"); shot(&mut h, "servers");
    press(&mut h, "Fewest players"); press(&mut h, "Hide full servers"); shot(&mut h, "servers fewest");
    assert_eq!(h.state().s.servers.order, (true, true));
    press(&mut h, "Most players"); h.state_mut().s.dialog = Some(Dialog::Servers { game: 606849621, text: "nonsense".into() }); h.run_steps(10); shot(&mut h, "servers wrong link");
    h.get_all_by_label("Join").nth(1).unwrap().click(); h.run_steps(10);
    assert!(h.state().s.dialog.is_none() && h.state().s.launch.as_ref().is_some_and(|l| l.ids == [1, 2, 3] && l.game == 606849621));
    // nobody selected, smallest window, and the states without servers
    let mut h = open(Demo::Normal, 860.0, 540.0);
    acts(&mut h, Act::Only(vec![])); acts(&mut h, Act::Ask(Dialog::Servers { game: 606849621, text: String::new() })); shot(&mut h, "servers small");
    h.get_all_by_label("Join").next().unwrap().click(); h.run_steps(10); assert!(h.state().s.dialog.is_some() && h.state().s.launch.is_none());
    let s = &mut h.state_mut().s; s.servers.pages.clear(); s.servers.again = Some(s.now + 9.0); h.run_steps(5); shot(&mut h, "servers break");
    let s = &mut h.state_mut().s; s.servers.again = None; s.servers.fail = Some(tb::web::Fail::Offline); h.run_steps(5); shot(&mut h, "servers offline");
    press(&mut h, "Try again"); assert!(!h.state().s.servers.pages[&(false, false)].list.is_empty());
}
#[test] fn friends_tab() {
    let mut h = open(Demo::Normal, 1040.0, 640.0);
    press(&mut h, "Friends"); shot(&mut h, "friends whose"); press(&mut h, "Friends of My main"); shot(&mut h, "friends");
    assert_eq!(h.state().s.friends.of, Some(1));
    h.get_by_label("Friends of My main").click(); h.run_steps(30); shot(&mut h, "friends menu"); h.key_press(eframe::egui::Key::Escape); h.run_steps(30);
    h.get_all_by_label("Join with 3").nth(1).unwrap().click(); h.run_steps(5);
    assert!(h.state().s.launch.as_ref().is_some_and(|l| l.ids == [1, 2, 3]));
    h.state_mut().s.find_friend = "nov".into(); h.run_steps(10); shot(&mut h, "friends search");
    // nobody selected: stay here and point at the players
    let mut h = open(Demo::Normal, 860.0, 540.0);
    acts(&mut h, Act::Only(vec![])); acts(&mut h, Act::Tab(Tab::Friends)); acts(&mut h, Act::FriendsOf(2)); shot(&mut h, "friends small");
    h.get_all_by_label("Join").next().unwrap().click(); h.run_steps(5);
    assert!(h.state().s.launch.is_none() && h.state().s.nudge > 0.0 && h.state().s.tab == Tab::Friends);
    let s = &mut h.state_mut().s; s.friends.loaded = false; s.friends.fail = Some(tb::web::Fail::Offline); h.run_steps(5); shot(&mut h, "friends offline");
    press(&mut h, "Try again"); assert!(!h.state().s.friends.list.is_empty());
    let mut h = open(Demo::Empty, 1040.0, 640.0); press(&mut h, "Friends"); shot(&mut h, "friends empty");
    // the website is in the menu of every signed-in account
    let mut h = open(Demo::Normal, 1040.0, 640.0); press(&mut h, "Accounts"); press(&mut h, "Options · Trading"); shot(&mut h, "website menu");
    press(&mut h, "Open in website"); assert!(h.state().s.toasts.iter().any(|t| t.text == "Opening the website as Trading"));
    press(&mut h, "Options · Old account"); assert!(h.query_by_label("Open in website").is_none());
}
#[test] fn export_and_import() {
    let mut h = open(Demo::Normal, 860.0, 540.0);
    press(&mut h, "Accounts"); shot(&mut h, "export button"); press(&mut h, "Export"); shot(&mut h, "export first");
    press(&mut h, "Set password"); assert_eq!((h.state().s.tab, h.state().s.set), (Tab::Settings, SetPage::Privacy));
    if let Some(Dialog::Password { one, two }) = &mut h.state_mut().s.dialog { *one = "long enough".into(); *two = "long enouhg".into(); }
    h.run_steps(5); shot(&mut h, "export password"); h.get_by_label("Save").click(); h.run_steps(5); assert!(h.state().s.dialog.is_some() && !h.state().s.locked);
    if let Some(Dialog::Password { two, .. }) = &mut h.state_mut().s.dialog { *two = "long enough".into(); }
    h.run_steps(5); press(&mut h, "Save"); assert!(h.state().s.locked && h.state().s.dialog.is_none()); shot(&mut h, "export settings");
    press(&mut h, "Accounts"); press(&mut h, "Export"); shot(&mut h, "export"); press(&mut h, "Export 7 accounts");
    assert_eq!(h.state_mut().s.pick.take(), Some(Pick::Save(vec![1, 2, 3, 4, 5, 6, 8])));
    press(&mut h, "Export"); press(&mut h, "Export 3 selected"); press(&mut h, "Export 3 accounts"); assert_eq!(h.state_mut().s.pick.take(), Some(Pick::Save(vec![1, 2, 3])));
    press(&mut h, "Import"); assert_eq!(h.state_mut().s.pick.take(), Some(Pick::Open));
    press(&mut h, "Add account"); shot(&mut h, "import button"); press(&mut h, "Import file"); assert_eq!(h.state_mut().s.pick.take(), Some(Pick::Open));
    acts(&mut h, Act::Ask(Dialog::Import { file: "TurtleBoot accounts.turtleboot".into(), password: "wrong one".into(), wrong: "Wrong password, or the file is damaged.".into(), busy: false })); shot(&mut h, "import");
    press(&mut h, "Cancel"); assert!(h.state().s.dialog.is_none());
}
#[test] fn links_and_cookies() {
    assert_eq!(place_id("https://www.roblox.com/games/6516141723/DOORS"), Some(6516141723));
    assert_eq!(place_id("doors"), None);
}
#[test] fn clicks_are_soft() {
    use tb::sound::{Style, click};
    for s in [Style::Soft, Style::Deep, Style::Crisp] {
        let v = click(s, 1.0); let peak = v.iter().fold(0f32, |a, b| a.max(b.abs()));
        assert!(peak > 0.05 && peak < 0.7 && v.last().unwrap().abs() < 0.01, "{s:?} {peak}");
    }
}
/// Pictures for the readme, only with made-up accounts: SCALE=2 SHOTS=folder cargo test --test ui readme -- --ignored
#[test] #[ignore] fn readme_pictures() {
    let mut h = open(Demo::Normal, 1040.0, 640.0); shot(&mut h, "readme home");
    acts(&mut h, Act::Tab(Tab::Accounts)); shot(&mut h, "readme accounts");
    acts(&mut h, Act::Ask(Dialog::Servers { game: 606849621, text: String::new() })); shot(&mut h, "readme servers"); h.state_mut().s.dialog = None; h.run_steps(30);
    acts(&mut h, Act::Tab(Tab::Friends)); acts(&mut h, Act::FriendsOf(1)); shot(&mut h, "readme friends");
    acts(&mut h, Act::Tab(Tab::Games)); acts(&mut h, Act::Only(vec![1, 2, 3, 4]));
    acts(&mut h, Act::Launch { game: 6516141723, ids: None, to: tb::launch::Target::Any }); h.run_steps(95); shot(&mut h, "readme games");
    h.run_steps(500); acts(&mut h, Act::Home(HomePage::Running)); shot(&mut h, "readme running");
}
/// The interface with live games from Roblox and no account: SHOTS=folder cargo test --test ui -- --ignored
#[test] #[ignore] fn live_look() {
    use tb::{engine::Backend, launch::Names};
    let dir = std::env::temp_dir().join(format!("turtleboot-look-{}", std::process::id()));
    let (back, say) = Backend::new(&dir, Names { exe: "none.exe".into(), locks: vec![], logs: dir.clone() }, None, || {});
    let mut s = State::open(back, Default::default(), say);
    for (id, n) in [(1u64, "My main"), (156, "Second")] { s.accounts.push(Account { id, name: n.into(), user: format!("user{id}"), ..Default::default() }); }
    s.back.as_ref().unwrap().faces(vec![1, 156]);
    let mut h = Harness::builder().with_size([1040.0, 640.0]).with_step_dt(1.0 / 60.0).with_context_setup(theme::install).wgpu().build_ui_state(|ui, app: &mut App| app.show(ui), App::new(s));
    let wait = |h: &mut H, f: fn(&State) -> bool| { let t = std::time::Instant::now(); while !f(&h.state().s) { assert!(t.elapsed().as_secs() < 20); h.run_steps(2); std::thread::sleep(std::time::Duration::from_millis(30)); } h.run_steps(40); };
    wait(&mut h, |s| s.games.len() >= 30 && s.games.iter().filter(|g| g.pic.is_some()).count() > 25 && s.accounts.iter().all(|a| a.pic.is_some()));
    shot(&mut h, "live home"); press(&mut h, "Games"); acts(&mut h, Act::Only(vec![1, 156])); shot(&mut h, "live games");
    h.state_mut().s.find_game = "doors".into(); wait(&mut h, |s| s.found.len() > 5 && s.found.iter().filter(|g| g.pic.is_some()).count() > 5); shot(&mut h, "live search");
    acts(&mut h, Act::Set(SetPage::Launching)); shot(&mut h, "live launching"); acts(&mut h, Act::Set(SetPage::About)); shot(&mut h, "live about");
    press(&mut h, "Home"); acts(&mut h, tb::pages::add("")); h.get_by_label("Paste cookies").click(); h.run_steps(40); shot(&mut h, "live paste");
    drop(h); _ = std::fs::remove_dir_all(dir);
}
