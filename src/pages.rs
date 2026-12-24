//! Sidebar and main area of every tab.
use crate::{MAC, ic, launch::Target, sound::{Kind, Style}, state::*, theme::*, web::{Friend, Kind as At}, widgets::*};
use eframe::egui::*;

#[derive(Default)]
pub struct Out { pub acts: Vec<Act>, pub menu: Option<Menu> }
impl Out {
    fn act(&mut self, on: bool, a: impl FnOnce() -> Act) { if on { self.acts.push(a()); } }
    /// Below a button, or at the pointer after a right click.
    fn menu(&mut self, ui: &Ui, r: &Response, items: Vec<Item>) {
        if r.secondary_clicked() {
            let p = ui.input(|i| i.pointer.latest_pos()).unwrap_or(r.rect.center());
            self.menu = Some(Menu { items, x: p.x, y: p.y, right: false, top: p.y, open: true, fresh: true });
        } else {
            self.menu = Some(Menu { items, x: r.rect.right(), y: r.rect.bottom() + 4.0, right: true, top: r.rect.top() - 4.0, open: true, fresh: true });
        }
    }
}

// ---------- menus ----------
pub fn account_menu(s: &State, a: &Account) -> Vec<Item> {
    let mut l = vec![];
    if let Some(c) = s.client(a.id) {
        l.push(item(ic::APP_WINDOW, "Show window", Act::Show(a.id)));
        l.push(item(ic::X, format!("Close {}", s.place(c.game)), Act::Close(vec![a.id])));
    }
    let edit = item(ic::PENCIL, "Edit", Act::Ask(Dialog::Edit { id: a.id, name: a.name.clone(), group: a.group.clone() }));
    let mut more = vec![edit];
    if !a.out { more.insert(0, item(ic::GLOBE, "Open in website", Act::Website(a.id))); }
    more[0].line = !l.is_empty();
    l.append(&mut more);
    l.push(if a.out { item(ic::LOG_IN, "Sign in again", Act::Ask(sign_in(a.id))) } else { item(ic::LOG_OUT, "Log out", Act::Ask(Dialog::LogOut(vec![a.id]))) });
    l.push(item(ic::TRASH_2, "Remove", Act::Ask(Dialog::Remove(vec![a.id]))).danger());
    l
}
fn play_menu(s: &State, ids: &[u64]) -> Vec<Item> {
    let mut g: Vec<_> = s.games.iter().filter(|g| g.fav || g.played > 0).collect();
    g.sort_by_key(|g| -g.played);
    let mut l: Vec<_> = g.iter().take(7).map(|g| item(ic::PLAY, &g.name, Act::Launch { game: g.id, ids: Some(ids.to_vec()), to: Target::Any }).game(g.id)).collect();
    l.push(item(ic::SEARCH, "Another game", Act::FindGame(ids.to_vec())).line());
    l
}
fn game_menu(g: &Game) -> Vec<Item> {
    let mut l = vec![item(ic::PLAY, "Join with selected", Act::Launch { game: g.id, ids: None, to: Target::Any })];
    if !g.squad.is_empty() { l.push(item(ic::USERS, format!("Join with last {}", many(g.squad.len(), "account")), Act::Launch { game: g.id, ids: Some(g.squad.clone()), to: Target::Any })); }
    l.push(item(ic::SERVER, "Join a certain server", Act::Ask(Dialog::Servers { game: g.id, text: String::new() })));
    l.push(if g.fav { item(ic::STAR_OFF, "Remove from favorites", Act::Fav(g.id, false)) } else { item(ic::STAR, "Add to favorites", Act::Fav(g.id, true)) }.line());
    l
}
pub fn add(group: &str) -> Act { Act::Ask(Dialog::Add { again: None, group: group.into(), paste: false, text: String::new(), busy: None }) }
pub fn sign_in(id: u64) -> Dialog { Dialog::Add { again: Some(id), group: String::new(), paste: false, text: String::new(), busy: None } }

// ---------- sidebar ----------
fn nav(ui: &mut Ui, s: &State, i: char, text: &str, count: Option<usize>, on: bool) -> bool {
    let r = line(ui, 38.0); space(ui, 2.0);
    let h = hit(ui, s, r, ("nav", text), text, None);
    let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, if s.settings.calm { 0.0 } else { 0.16 });
    let p = ui.painter();
    p.rect_filled(r, 10.0, mix(mix(BG, HOVER, h.hot), ACTIVE, t));
    let c = mix(TEXT2, TEXT, t.max(h.hot));
    icon(p, pos2(r.left() + 21.0, r.center().y), i, 15.5, c);
    label(p, pos2(r.left() + 42.0, r.center().y), L, text, 13.5, W::Semi, c, r.width() - 80.0);
    if let Some(n) = count { label(p, pos2(r.right() - 14.0, r.center().y), R, &n.to_string(), 12.0, W::Medium, MUTED, 40.0); }
    h.clicked()
}
fn shortcut(ui: &mut Ui, s: &State, i: char, name: &str, sub: &str) -> bool {
    let r = line(ui, 46.0); space(ui, 2.0);
    let h = hit(ui, s, r, ("short", name), name, None);
    let p = ui.painter();
    p.rect_filled(r, 10.0, mix(BG, HOVER, h.hot));
    icon(p, pos2(r.left() + 21.0, r.center().y), i, 15.5, TEXT2);
    two(p, Rect::from_min_max(pos2(r.left() + 42.0, r.top()), pos2(r.right() - 8.0, r.bottom())), name, sub, mix(TEXT2, TEXT, h.hot));
    h.clicked()
}
/// Card at the bottom of the sidebar, like a signed-in profile.
fn footer(ui: &mut Ui, s: &State, out: &mut Out, r: Rect, a: &str, b: &str, faces: &[u64], items: impl FnOnce() -> Vec<Item>) {
    ui.painter().rect_filled(r, RADIUS, CARD);
    let mut x = r.left() + 26.0;
    if faces.is_empty() { logo(ui.painter(), pos2(x, r.center().y), 26.0); }
    for id in faces.iter().take(3) {
        if let Some(acc) = s.account(*id) { let c = pos2(x, r.center().y); ui.painter().circle_filled(c, 15.0, CARD); face(ui.painter(), c, 26.0, acc.pic.as_ref(), 1.0); x += 12.0; }
    }
    if !faces.is_empty() { x -= 12.0; }
    two(ui.painter(), Rect::from_min_max(pos2(x + 24.0, r.top()), pos2(r.right() - 38.0, r.bottom())), a, b, TEXT);
    let m = icon_button(ui, s, pos2(r.right() - 22.0, r.center().y), ic::ELLIPSIS_VERTICAL, "Options");
    if m.clicked() { let l = items(); out.menu(ui, &m, l); }
}

pub fn side(ui: &mut Ui, s: &State, out: &mut Out) {
    let full = ui.max_rect();
    let foot = Rect::from_min_max(pos2(full.left(), full.bottom() - 58.0), full.right_bottom());
    let head = line(ui, 44.0);
    let name = match s.tab { Tab::Home => "Home", Tab::Accounts => "Accounts", Tab::Games | Tab::Friends => "Players", Tab::Settings => "Settings" };
    label(ui.painter(), pos2(head.left() + 8.0, head.center().y), L, name, 21.0, W::Semi, TEXT, 160.0);
    if icon_button(ui, s, pos2(head.right() - 16.0, head.center().y + 1.0), ic::CHEVRON_LEFT, "Hide sidebar").clicked() { out.acts.push(Act::Side(false)); }
    space(ui, 12.0);
    let team = s.team();
    let playing = s.clients.len();
    match s.tab {
        Tab::Home => {
            out.act(nav(ui, s, ic::LAYOUT_DASHBOARD, "Overview", None, s.home == HomePage::Overview), || Act::Home(HomePage::Overview));
            out.act(nav(ui, s, ic::ACTIVITY, "Running", (playing > 0).then_some(playing), s.home == HomePage::Running), || Act::Home(HomePage::Running));
            out.act(nav(ui, s, ic::HISTORY, "Recent Games", None, s.home == HomePage::Recent), || Act::Home(HomePage::Recent));
            space(ui, 18.0);
            out.act(shortcut(ui, s, ic::USER_PLUS, "Add Account", "Sign in or paste cookies"), || add(""));
            out.act(shortcut(ui, s, ic::LINK, "Join by Link", "Game or private server"), || Act::Ask(Dialog::Join { text: String::new() }));
            space(ui, 10.0);
            out.act(shortcut(ui, s, ic::LAYOUT_GRID, "Sort Windows", "All on one screen"), || Act::Sort);
            out.act(shortcut(ui, s, ic::CIRCLE_X, "Close All Roblox", &if s.open > 0 { format!("{} open", many(s.open, "window")) } else { "Nothing is open".into() }), || Act::CloseAll);
        }
        Tab::Accounts => {
            let lost = s.accounts.iter().filter(|a| a.out).count();
            out.act(nav(ui, s, ic::USERS, "All Accounts", Some(s.accounts.len()), s.filter == Filter::All), || Act::Filter(Filter::All));
            if lost > 0 || s.filter == Filter::SignedOut { out.act(nav(ui, s, ic::CIRCLE_ALERT, "Signed Out", Some(lost), s.filter == Filter::SignedOut), || Act::Filter(Filter::SignedOut)); }
            for g in &s.groups {
                let f = Filter::Group(g.clone());
                out.act(nav(ui, s, ic::FOLDER, g, Some(s.accounts.iter().filter(|a| a.group == *g).count()), s.filter == f), || Act::Filter(f));
            }
            space(ui, 18.0);
            out.act(shortcut(ui, s, ic::PLUS, "New Group", "Sort your accounts"), || Act::Ask(Dialog::Group { old: None, name: String::new() }));
        }
        Tab::Settings => for (p, i, t) in [(SetPage::General, ic::SLIDERS_HORIZONTAL, "General"), (SetPage::Launching, ic::ROCKET, "Launching"), (SetPage::Privacy, ic::SHIELD, "Privacy"), (SetPage::About, ic::INFO, "About")] {
            out.act(nav(ui, s, i, t, None, s.set == p), || Act::Set(p));
        },
        Tab::Games | Tab::Friends => players(ui, s, out, foot.top() - 10.0, &team),
    }
    if matches!(s.tab, Tab::Games | Tab::Friends) && !s.accounts.is_empty() {
        let (a, b) = match team.len() { 0 => ("Nobody selected".into(), "Pick who plays"), n => (format!("{n} selected"), if s.tab == Tab::Friends { "Join a friend" } else { "Press a game" }) };
        footer(ui, s, out, foot, &a, b, &team, || vec![
            item(ic::LIST_CHECKS, "Select everyone", Act::Only(s.ready())),
            item(ic::CIRCLE_X, "Select nobody", Act::Only(vec![])),
            item(ic::USERS, "Manage accounts", Act::Tab(Tab::Accounts)).line(),
        ]);
    } else {
        let b = if playing > 0 { format!("{playing} in a game") } else { "Nobody is playing".into() };
        footer(ui, s, out, foot, &many(s.accounts.len(), "account"), &b, &[], || {
            let mut l = vec![item(ic::USER_PLUS, "Add account", add(""))];
            if s.open > 0 { l.push(item(ic::LAYOUT_GRID, "Sort windows", Act::Sort).line()); l.push(item(ic::CIRCLE_X, "Close all Roblox", Act::CloseAll).danger()); }
            l
        });
    }
}

fn players(ui: &mut Ui, s: &State, out: &mut Out, bottom: f32, team: &[u64]) {
    if s.accounts.is_empty() {
        let r = line(ui, 40.0);
        label(ui.painter(), pos2(r.left() + 8.0, r.top() + 10.0), L, "Accounts you add show up here.", 12.5, W::Regular, MUTED, r.width());
        out.act(shortcut(ui, s, ic::USER_PLUS, "Add Account", "Sign in or paste cookies"), || add(""));
        return;
    }
    let area = Rect::from_min_max(ui.cursor().min, pos2(ui.max_rect().right() + 8.0, bottom));
    let dt = (s.now - s.nudge) as f32; // "select somebody first"
    let shake = if dt < 0.4 && !s.settings.calm { ui.ctx().request_repaint(); (dt * 38.0).sin() * 5.0 * (1.0 - dt / 0.4) } else { 0.0 };
    let mut c = ui.new_child(UiBuilder::new().max_rect(area.translate(vec2(shake, 0.0))).id_salt("players"));
    ScrollArea::vertical().auto_shrink(false).show(&mut c, |ui| {
        let w = ui.available_width() - 8.0;
        for g in s.groups.iter().map(String::as_str).chain([""]) {
            let l: Vec<_> = s.accounts.iter().filter(|a| a.group == g).collect();
            if l.is_empty() { continue; }
            let ids: Vec<u64> = l.iter().filter(|a| !a.out).map(|a| a.id).collect();
            let full = !ids.is_empty() && ids.iter().all(|i| team.contains(i));
            let mut r = line(ui, 26.0); r.max.x = r.left() + w;
            let name = if !g.is_empty() { g } else if s.groups.is_empty() { "Everyone" } else { "No group" };
            let h = hit(ui, s, r, ("group", g), &format!("{} group {name}", if full { "Clear" } else { "Select" }), None);
            label(ui.painter(), pos2(r.left() + 8.0, r.center().y), L, name, 12.0, W::Medium, mix(MUTED, TEXT, h.hot), w - 70.0);
            if h.hot > 0.0 { label(ui.painter(), pos2(r.right() - 10.0, r.center().y), R, if full { "Clear" } else { "Select" }, 12.0, W::Medium, MUTED.gamma_multiply(h.hot), 60.0); }
            out.act(h.clicked(), || Act::Choose(ids, !full));
            for a in l {
                let mut r = line(ui, 46.0); r.max.x = r.left() + w; space(ui, 2.0);
                player(ui, s, out, r, a);
            }
            space(ui, 8.0);
        }
    });
}
fn player(ui: &mut Ui, s: &State, out: &mut Out, r: Rect, a: &Account) {
    let on = !a.out && s.chosen.contains(&a.id);
    let h = hit(ui, s, r, ("player", a.id), &a.name, if a.out { None } else { Some(on) });
    let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, if s.settings.calm { 0.0 } else { 0.18 });
    let bg = mix(mix(BG, HOVER, h.hot), ACTIVE, t);
    let c = s.client(a.id);
    let p = ui.painter();
    p.rect_filled(r, 10.0, bg);
    face(p, pos2(r.left() + 23.0, r.center().y), 28.0, a.pic.as_ref(), if a.out { 0.35 } else { 1.0 });
    if c.is_some() { dot(p, pos2(r.left() + 23.0, r.center().y), 28.0, bg); }
    let sub = if a.out { "Signed out".into() } else { c.map_or(a.user.clone(), |c| format!("In {}", s.place(c.game))) };
    two(p, Rect::from_min_max(pos2(r.left() + 47.0, r.top()), pos2(r.right() - if a.out { 58.0 } else { 34.0 }, r.bottom())), &a.name, &sub, if a.out { MUTED } else { mix(TEXT2, TEXT, t.max(h.hot)) });
    if a.out { label(p, pos2(r.right() - 12.0, r.center().y), R, "Sign in", 12.0, W::Medium, mix(ACCENT, TEXT, h.hot * 0.4), 60.0); }
    else { icon(p, pos2(r.right() - 18.0, r.center().y), ic::CHECK, 15.0 * (0.6 + 0.4 * spring(t)), ACCENT.gamma_multiply(t)); }
    if h.r.secondary_clicked() { out.menu(ui, &h.r, account_menu(s, a)); }
    if h.clicked() { out.acts.push(if a.out { Act::Ask(sign_in(a.id)) } else { Act::Choose(vec![a.id], !on) }); }
}

// ---------- main area ----------
pub fn main(ui: &mut Ui, s: &mut State, out: &mut Out) {
    match s.tab {
        Tab::Home => match s.home { HomePage::Overview => overview(ui, s, out), HomePage::Running => running(ui, s, out), HomePage::Recent => recent(ui, s, out) },
        Tab::Accounts => accounts(ui, s, out),
        Tab::Games => games(ui, s, out),
        Tab::Friends => friends(ui, s, out),
        Tab::Settings => settings(ui, s, out),
    }
}
fn empty(ui: &mut Ui, s: &State, i: char, head: &str, text: &str, button: &str) -> bool {
    let r = line(ui, (ui.clip_rect().height() - 90.0).max(260.0));
    let c = r.center() - vec2(0.0, 30.0);
    icon(ui.painter(), c - vec2(0.0, 44.0), i, 24.0, MUTED);
    label(ui.painter(), c - vec2(0.0, 10.0), C, head, 15.0, W::Semi, TEXT, r.width());
    label(ui.painter(), c + vec2(0.0, 14.0), C, text, 13.0, W::Regular, MUTED, r.width());
    let w = button_width(ui.painter(), None, button);
    crate::widgets::button(ui, s, Rect::from_center_size(c + vec2(0.0, 56.0), vec2(w.round(), 32.0)), None, button, K::Main, true)
}
fn faces(p: &Painter, s: &State, ids: &[u64], left: Pos2, size: f32, behind: Color32) -> f32 {
    let mut x = left.x + size / 2.0;
    for a in ids.iter().take(5).filter_map(|i| s.account(*i)) { p.circle_filled(pos2(x, left.y), size / 2.0 + 2.0, behind); face(p, pos2(x, left.y), size, a.pic.as_ref(), 1.0); x += size * 0.72; }
    if ids.len() > 5 { x += 6.0; x = label(p, pos2(x - size * 0.2, left.y), L, &format!("+{}", ids.len() - 5), 12.0, W::Medium, MUTED, 50.0).right() + size * 0.3; }
    x
}
/// Row that joins a game when pressed.
fn game_row(ui: &mut Ui, s: &State, out: &mut Out, r: Rect, g: &Game, first: bool, last: bool) {
    let ids: Vec<u64> = g.squad.iter().copied().filter(|i| s.account(*i).is_some_and(|a| !a.out)).collect();
    let h = hit(ui, s, r, ("game", g.id), &format!("Join {} again", g.name), None);
    let e = |b| if b { 10 } else { 0 };
    ui.painter().rect_filled(r, CornerRadius { nw: e(first), ne: e(first), sw: e(last), se: e(last) }, HOVER.gamma_multiply(h.hot));
    let bg = mix(CARD, HOVER, h.hot);
    picture(ui.painter(), Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(36.0)), g.pic.as_ref(), 8.0, Color32::WHITE);
    let sub = if g.played > 0 && !ids.is_empty() { format!("{} with {}", ago(g.played), many(ids.len(), "account")) } else { ago(g.played) };
    two(ui.painter(), Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(r.right() - 200.0, r.bottom())), &g.name, &sub, TEXT);
    let m = icon_button(ui, s, pos2(r.right() - 24.0, r.center().y), ic::ELLIPSIS_VERTICAL, &format!("Options · {}", g.name));
    let right = r.right() - 50.0;
    let w = ids.len().min(5) as f32 * 24.0 * 0.72 + 7.0 + if ids.len() > 5 { 24.0 } else { 0.0 };
    faces(ui.painter(), s, &ids, pos2(right - w - 46.0 * h.hot, r.center().y), 24.0, bg);
    label(ui.painter(), pos2(right - 2.0, r.center().y), R, "Join", 12.5, W::Medium, ACCENT.gamma_multiply(h.hot), 60.0);
    if m.clicked() { out.menu(ui, &m, game_menu(g)); }
    if h.r.secondary_clicked() { out.menu(ui, &h.r, game_menu(g)); }
    out.act(h.clicked(), || Act::Launch { game: g.id, ids: (!ids.is_empty()).then_some(ids), to: Target::Any });
}
fn client_row(ui: &mut Ui, s: &State, out: &mut Out, r: Rect, c: &Client, sub: Option<&str>) {
    let Some(a) = s.account(c.account) else { return };
    let at = pos2(r.left() + 32.0, r.center().y);
    face(ui.painter(), at, 32.0, a.pic.as_ref(), 1.0); dot(ui.painter(), at, 32.0, CARD);
    two(ui.painter(), Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(r.right() - 230.0, r.bottom())), &a.name, sub.unwrap_or(&a.user), TEXT);
    label(ui.painter(), pos2(r.right() - 156.0, r.center().y), R, &format!("{:.1} GB", c.mb as f32 / 1024.0), 12.5, W::Regular, MUTED, 60.0);
    label(ui.painter(), pos2(r.right() - 84.0, r.center().y), R, &uptime(c.since), 12.5, W::Medium, TEXT2, 70.0);
    out.act(icon_button(ui, s, pos2(r.right() - 56.0, r.center().y), ic::APP_WINDOW, &format!("Show window · {}", a.name)).clicked(), || Act::Show(a.id));
    out.act(icon_button(ui, s, pos2(r.right() - 24.0, r.center().y), ic::X, &format!("Close · {}", a.name)).clicked(), || Act::Close(vec![a.id]));
    ui.ctx().request_repaint_after_secs(1.0);
}
fn at_right(r: Rect) -> Pos2 { pos2(r.right() - 2.0, r.center().y) }

fn overview(ui: &mut Ui, s: &State, out: &mut Out) {
    if s.accounts.is_empty() {
        out.act(empty(ui, s, ic::USERS, "Add your first account", "Sign in through Roblox or paste a cookie. There is no limit.", "Add account"), || add(""));
        return;
    }
    title(ui, "Overview");
    let recent = s.recent();
    if let Some(g) = recent.first() {
        let h = section(ui, "Last Played");
        out.act(link(ui, s, at_right(h), "All games", true, MUTED).0, || Act::Tab(Tab::Games));
        let r = card(ui, &[76.0])[0];
        let ids: Vec<u64> = g.squad.iter().copied().filter(|i| s.account(*i).is_some_and(|a| !a.out)).collect();
        picture(ui.painter(), Rect::from_center_size(pos2(r.left() + 40.0, r.center().y), Vec2::splat(48.0)), g.pic.as_ref(), 10.0, Color32::WHITE);
        let (go, x) = button_at(ui, s, pos2(r.right() - 16.0, r.center().y), None, "Join again", K::Main, !s.busy());
        two(ui.painter(), Rect::from_min_max(pos2(r.left() + 78.0, r.top()), pos2(x - 130.0, r.bottom())), &g.name, &format!("{} with {}", ago(g.played), many(ids.len(), "account")), TEXT);
        let w = ids.len().min(5) as f32 * 24.0 * 0.72 + 7.0;
        faces(ui.painter(), s, &ids, pos2(x - 16.0 - w, r.center().y), 24.0, CARD);
        out.act(go, || Act::Launch { game: g.id, ids: (!ids.is_empty()).then_some(ids), to: Target::Any });
        space(ui, 20.0);
    }
    let lost: Vec<_> = s.accounts.iter().filter(|a| a.out).collect();
    let h = section(ui, "Accounts");
    out.act(link(ui, s, at_right(h), "Manage", true, MUTED).0, || Act::Tab(Tab::Accounts));
    let mut rows = vec![42.0, 42.0]; rows.extend(lost.iter().take(3).map(|_| 58.0));
    let r = card(ui, &rows);
    fact(ui, r[0], "Ready to play", &format!("{} of {}", s.accounts.len() - lost.len(), s.accounts.len()), TEXT);
    let n = s.clients.len();
    fact(ui, r[1], "In a game", &if n == 0 { "None".into() } else { n.to_string() }, if n == 0 { TEXT } else { ACCENT });
    for (a, r) in lost.iter().zip(&r[2..]) {
        face(ui.painter(), pos2(r.left() + 32.0, r.center().y), 32.0, a.pic.as_ref(), 0.45);
        two(ui.painter(), Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(r.right() - 120.0, r.bottom())), &a.name, "Signed out by Roblox", TEXT);
        ui.push_id(a.id, |ui| out.act(link(ui, s, pos2(r.right() - 16.0, r.center().y), "Sign in", true, ACCENT).0, || Act::Ask(sign_in(a.id))));
    }
    space(ui, 20.0);
    if !s.clients.is_empty() {
        let h = section(ui, "Running");
        out.act(link(ui, s, at_right(h), "Show all", true, MUTED).0, || Act::Home(HomePage::Running));
        let l: Vec<_> = s.clients.iter().rev().take(3).collect();
        let r = card(ui, &vec![58.0; l.len()]);
        for (c, r) in l.iter().zip(r) { client_row(ui, s, out, r, c, Some(s.place(c.game))); }
        space(ui, 20.0);
    }
    if recent.len() > 1 {
        let h = section(ui, "Recent Games");
        out.act(link(ui, s, at_right(h), "All recent", true, MUTED).0, || Act::Home(HomePage::Recent));
        let l = &recent[1..recent.len().min(4)];
        let r = card(ui, &vec![58.0; l.len()]);
        for (i, (g, r)) in l.iter().zip(r).enumerate() { game_row(ui, s, out, r, g, i == 0, i + 1 == l.len()); }
    }
}
fn recent(ui: &mut Ui, s: &State, out: &mut Out) {
    let l = s.recent();
    if l.is_empty() { out.act(empty(ui, s, ic::HISTORY, "Nothing played yet", "Games you join show up here with the accounts you used.", "Show games"), || Act::Tab(Tab::Games)); return; }
    title(ui, "Recent Games");
    let r = card(ui, &vec![58.0; l.len()]);
    for (i, (g, r)) in l.iter().zip(r).enumerate() { game_row(ui, s, out, r, g, i == 0, i + 1 == l.len()); }
}
fn running(ui: &mut Ui, s: &State, out: &mut Out) {
    if s.clients.is_empty() && s.open == 0 { out.act(empty(ui, s, ic::ACTIVITY, "Nothing is running", "Select accounts, press a game, and their windows show up here.", "Show games"), || Act::Tab(Tab::Games)); return; }
    let t = title(ui, "Running");
    let (go, x) = button_at(ui, s, pos2(t.right(), t.center().y), None, "Close all", K::Danger, true);
    out.act(go, || Act::CloseAll);
    out.act(button_at(ui, s, pos2(x - 8.0, t.center().y), Some(ic::LAYOUT_GRID), "Sort windows", K::Soft, true).0, || Act::Sort);
    let mut order: Vec<u64> = vec![]; for c in &s.clients { if !order.contains(&c.game) { order.push(c.game); } }
    for id in order {
        let l: Vec<_> = s.clients.iter().filter(|c| c.game == id).collect();
        let h = section(ui, s.place(id));
        if l.len() > 1 { let ids = l.iter().map(|c| c.account).collect(); ui.push_id(id, |ui| out.act(link(ui, s, at_right(h), &format!("Close {}", l.len()), false, MUTED).0, || Act::Close(ids))); }
        let r = card(ui, &vec![58.0; l.len()]);
        for (c, r) in l.iter().zip(r) { client_row(ui, s, out, r, c, None); }
        space(ui, 20.0);
    }
    let others = s.open.saturating_sub(s.clients.len());
    if others > 0 {
        section(ui, "Not Started Here");
        let r = card(ui, &[42.0])[0];
        fact(ui, r, "Other Roblox windows", &others.to_string(), TEXT);
    }
}

fn accounts(ui: &mut Ui, s: &mut State, out: &mut Out) {
    let group = if let Filter::Group(g) = &s.filter { g.clone() } else { String::new() };
    if s.accounts.is_empty() { out.act(empty(ui, s, ic::USERS, "No accounts yet", "Sign in through Roblox or paste a cookie.", "Add account"), || add("")); return; }
    let name = match &s.filter { Filter::All => "All Accounts".into(), Filter::SignedOut => "Signed Out".into(), Filter::Group(g) => g.clone() };
    let t = title(ui, &name);
    let (go, x) = button_at(ui, s, pos2(t.right(), t.center().y), Some(ic::PLUS), "Add account", K::Main, true);
    out.act(go, || add(&group));
    let (go, x) = button_at(ui, s, pos2(x - 8.0, t.center().y), None, "Export", K::Soft, true);
    out.act(go, || Act::Ask(Dialog::Export { all: true }));
    let (go, x) = button_at(ui, s, pos2(x - 8.0, t.center().y), None, "Import", K::Soft, true);
    out.act(go, || Act::Pick(Pick::Open));
    if !group.is_empty() && icon_button(ui, s, pos2(x - 24.0, t.center().y), ic::PENCIL, "Edit group").clicked() { out.acts.push(Act::Ask(Dialog::Group { old: Some(group.clone()), name: group.clone() })); }
    let mut q = std::mem::take(&mut s.find_account);
    let r = line(ui, 38.0); field(ui, r, Some(ic::SEARCH), &mut q, "Search accounts", "find"); space(ui, 16.0);
    let low = q.to_lowercase();
    let list: Vec<Account> = s.accounts.iter().filter(|a| match &s.filter { Filter::All => true, Filter::SignedOut => a.out, Filter::Group(g) => a.group == *g })
        .filter(|a| a.name.to_lowercase().contains(&low) || a.user.to_lowercase().contains(&low)).cloned().collect();
    s.find_account = q;
    let ids: Vec<u64> = list.iter().map(|a| a.id).collect();
    let picked: Vec<u64> = ids.iter().copied().filter(|i| s.chosen.contains(i)).collect();
    let h = section(ui, &if picked.is_empty() { many(list.len(), "account") } else { format!("{} selected", picked.len()) });
    let mut p = at_right(h);
    if picked.is_empty() {
        if !ids.is_empty() { out.act(link(ui, s, p, "Select all", false, MUTED).0, || Act::Choose(ids.clone(), true)); }
    } else {
        let live: Vec<u64> = picked.iter().copied().filter(|i| s.account(*i).is_some_and(|a| !a.out)).collect();
        let mut add = |ui: &mut Ui, text: &str, c| { let (go, x) = link(ui, s, p, text, false, c); p.x = x - 18.0; go };
        out.act(add(ui, "Remove", RED), || Act::Ask(Dialog::Remove(picked.clone())));
        if !live.is_empty() { out.act(add(ui, "Log out", MUTED), || Act::Ask(Dialog::LogOut(live.clone()))); }
        out.act(add(ui, "Clear", MUTED), || Act::Choose(ids.clone(), false));
        if !live.is_empty() {
            let r = link(ui, s, p, "Play", false, ACCENT);
            if r.0 { out.menu = Some(Menu { items: play_menu(s, &live), x: p.x + 6.0, y: p.y + 16.0, right: true, top: p.y - 16.0, open: true, fresh: true }); }
        }
    }
    if list.is_empty() {
        let r = card(ui, &[64.0])[0];
        let t = if !low.is_empty() { "No account matches your search." } else if s.filter == Filter::SignedOut { "Every account is signed in." } else { "This group is empty. Edit an account to move it here." };
        label(ui.painter(), pos2(r.left() + 16.0, r.center().y), L, t, 13.5, W::Regular, MUTED, r.width() - 32.0);
        return;
    }
    let rows = card(ui, &vec![56.0; list.len()]);
    let wide = rows[0].width() > 620.0;
    for (n, (a, r)) in list.iter().zip(rows).enumerate() {
        if !ui.is_rect_visible(r) { continue; }
        let on = s.chosen.contains(&a.id);
        let h = hit(ui, s, r, ("account", a.id), &a.name, Some(on));
        let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, if s.settings.calm { 0.0 } else { 0.18 });
        let c = s.client(a.id);
        let bg = mix(mix(CARD, HOVER, h.hot), ACTIVE, t);
        let p = ui.painter();
        let (top, end) = (if n == 0 { 10 } else { 0 }, if n + 1 == list.len() { 10 } else { 0 });
        p.rect_filled(r.with_min_y(r.top() + if n > 0 { 0.5 } else { 0.0 }), CornerRadius { nw: top, ne: top, sw: end, se: end }, if t.max(h.hot) > 0.0 { bg } else { Color32::TRANSPARENT });
        let at = pos2(r.left() + 32.0, r.center().y);
        face(p, at, 32.0, a.pic.as_ref(), if a.out { 0.4 } else { 1.0 });
        if c.is_some() { dot(p, at, 32.0, bg); }
        let state = r.right() - if wide { 312.0 } else { 216.0 };
        two(p, Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(state - 12.0, r.bottom())), &a.name, &a.user, TEXT);
        let (text, color) = if a.out { ("Signed out", WARN) } else { c.map_or(("Ready", MUTED), |c| (s.place(c.game), ACCENT)) };
        label(p, pos2(state, r.center().y), L, text, 12.5, W::Medium, color, 104.0);
        if wide { label(p, pos2(state + 116.0, r.center().y), L, &ago(a.used), 12.5, W::Regular, MUTED, 90.0); }
        icon(p, pos2(r.right() - 90.0, r.center().y), ic::CHECK, 15.0 * (0.6 + 0.4 * spring(t)), ACCENT.gamma_multiply(t));
        let y = r.center().y;
        if a.out { if icon_button(ui, s, pos2(r.right() - 56.0, y), ic::LOG_IN, &format!("Sign in · {}", a.name)).clicked() { out.acts.push(Act::Ask(sign_in(a.id))); } }
        else { let b = icon_button(ui, s, pos2(r.right() - 56.0, y), ic::PLAY, &format!("Play · {}", a.name)); if b.clicked() { out.menu(ui, &b, play_menu(s, &[a.id])); } }
        let m = icon_button(ui, s, pos2(r.right() - 24.0, y), ic::ELLIPSIS_VERTICAL, &format!("Options · {}", a.name));
        if m.clicked() { out.menu(ui, &m, account_menu(s, a)); }
        if h.r.secondary_clicked() { out.menu(ui, &h.r, account_menu(s, a)); }
        if h.clicked() {
            let from = s.last_row.and_then(|l| ids.iter().position(|i| *i == l)).filter(|_| ui.input(|i| i.modifiers.shift));
            let range = from.map_or(n..=n, |f| f.min(n)..=f.max(n));
            out.acts.push(Act::Choose(ids[range].to_vec(), !on));
            s.last_row = Some(a.id);
        }
    }
}

fn games(ui: &mut Ui, s: &mut State, out: &mut Out) {
    title(ui, "Games");
    let mut q = std::mem::take(&mut s.find_game);
    let r = line(ui, 38.0);
    let f = field(ui, r, Some(ic::SEARCH), &mut q, "Search, or paste a game link", "find");
    if f.changed() { s.typed = s.now; }
    space(ui, 16.0);
    let low = q.trim().to_lowercase();
    let link = read_link(&q, None);
    s.find_game = q;
    let s = &*s;
    if !low.is_empty() {
        let mut l: Vec<Game> = s.games.iter().filter(|g| g.name.to_lowercase().contains(&low)).cloned().collect();
        let to = link.as_ref().map_or(Target::Any, |(_, t)| t.clone());
        if let Some((id, _)) = link { l = vec![s.found.first().or(s.game(id)).cloned().unwrap_or(Game { id, name: if id == 0 { "Private server".into() } else { "Game from your link".into() }, ..Game::default() })]; }
        else { for g in &s.found { if !l.iter().any(|x| x.id == g.id) { l.push(g.clone()); } } }
        let wait = s.looking || (s.back.is_some() && s.find_game.trim() != s.asked);
        let h = section(ui, &if wait && l.is_empty() { "Searching…".into() } else { many(l.len(), "result") });
        if wait { spinner(ui, at_right(h) - vec2(8.0, 0.0), 6.0, MUTED); }
        if l.is_empty() && !wait { let r = card(ui, &[64.0])[0]; label(ui.painter(), pos2(r.left() + 16.0, r.center().y), L, if s.no_net { "Could not reach Roblox. Check your internet." } else { "Nothing found. You can also paste the link of the game." }, 13.5, W::Regular, MUTED, r.width() - 32.0); }
        out.act(l.len() == 1 && f.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)), || Act::Launch { game: l[0].id, ids: None, to: to.clone() });
        return grid(ui, s, out, &l, &to);
    }
    let (fav, rest): (Vec<Game>, Vec<Game>) = s.games.iter().filter(|g| g.fav || g.popular || g.played > 0).cloned().partition(|g| g.fav);
    if !fav.is_empty() { section(ui, "Favorites"); grid(ui, s, out, &fav, &Target::Any); space(ui, 12.0); }
    if !rest.is_empty() { section(ui, if fav.is_empty() { "Popular" } else { "More" }); grid(ui, s, out, &rest, &Target::Any); }
}
fn grid(ui: &mut Ui, s: &State, out: &mut Out, l: &[Game], to: &Target) {
    const GAP: f32 = 14.0;
    let w = ui.available_width();
    let n = ((w + GAP) / (132.0 + GAP)).floor().max(2.0);
    let size = ((w - GAP * (n - 1.0)) / n).floor();
    let team = s.team().len();
    for row in l.chunks(n as usize) {
        let area = line(ui, size + 52.0);
        for (i, g) in row.iter().enumerate() {
            let r = Rect::from_min_size(area.min + vec2(i as f32 * (size + GAP), 0.0), vec2(size, size + 42.0));
            if !ui.is_rect_visible(r) { continue; }
            let h = hit(ui, s, r, ("cover", g.id), &format!("Join {}", g.name), None);
            let press = ui.ctx().animate_bool_with_time(h.r.id.with("down"), h.down, 0.08);
            let pic = Rect::from_min_size(r.min, Vec2::splat(size));
            let small = pic.shrink(press * 2.0);
            let p = ui.painter();
            // keep the texture size fixed while the cover shrinks a little
            p.rect_filled(small, 12.0, BTN);
            picture_in(p, small, size, g.pic.as_ref(), 12.0);
            if h.hot > 0.0 {
                p.rect_filled(small, 12.0, Color32::from_black_alpha((150.0 * h.hot) as u8));
                let c = pic.center();
                p.circle_filled(c - vec2(0.0, 8.0), 17.0 + 2.0 * h.hot, Color32::WHITE.gamma_multiply(h.hot));
                icon(p, c - vec2(-1.0, 8.0), ic::PLAY, 16.0, BG.gamma_multiply(h.hot));
                let t = if team == 0 { "Select players".to_owned() } else { format!("Join with {team}") };
                label(p, c + vec2(0.0, 27.0), C, &t, 12.0, W::Semi, TEXT.gamma_multiply(h.hot), size - 12.0);
            }
            label(p, pos2(r.left(), pic.bottom() + 15.0), L, &g.name, 13.0, W::Semi, TEXT, size);
            label(p, pos2(r.left(), pic.bottom() + 32.0), L, &if g.playing > 0 { format!("{} playing", short(g.playing)) } else if g.played > 0 { ago(g.played) } else { String::new() }, 12.0, W::Regular, MUTED, size);
            if h.hot > 0.4 || ui.rect_contains_pointer(r) {
                let m = icon_button(ui, s, pos2(pic.right() - 20.0, pic.top() + 20.0), ic::ELLIPSIS_VERTICAL, &format!("Options · {}", g.name));
                if m.clicked() { out.menu(ui, &m, game_menu(g)); }
            }
            if h.r.secondary_clicked() { out.menu(ui, &h.r, game_menu(g)); }
            out.act(h.clicked(), || Act::Launch { game: g.id, ids: None, to: to.clone() });
        }
    }
}

/// Friends of one account. Everybody who is selected on the left can join them.
fn friends(ui: &mut Ui, s: &mut State, out: &mut Out) {
    let t = title(ui, "Friends");
    let ready = s.ready();
    if ready.is_empty() { out.act(empty(ui, s, ic::HEART, "No account is signed in", "Add an account and its friends show up here.", "Add account"), || add("")); return; }
    let Some(of) = s.friends.of.and_then(|i| s.account(i)).filter(|a| !a.out).cloned() else {
        section(ui, "Whose friends do you want to see?");
        let rows = card(ui, &vec![56.0; ready.len()]);
        for (id, r) in ready.iter().zip(rows) {
            let Some(a) = s.account(*id).filter(|_| ui.is_rect_visible(r)) else { continue };
            let h = hit(ui, s, r, ("whose", id), &format!("Friends of {}", a.name), None);
            ui.painter().rect_filled(r.shrink2(vec2(4.0, 3.0)), 8.0, Color32::WHITE.gamma_multiply(0.04 * h.hot));
            face(ui.painter(), pos2(r.left() + 32.0, r.center().y), 32.0, a.pic.as_ref(), 1.0);
            two(ui.painter(), Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(r.right() - 40.0, r.bottom())), &a.name, &a.user, TEXT);
            icon(ui.painter(), pos2(r.right() - 22.0, r.center().y), ic::CHEVRON_RIGHT, 15.0, mix(MUTED, TEXT, h.hot));
            out.act(h.clicked(), || Act::FriendsOf(*id));
        }
        return;
    };
    // whose friends these are
    let w = (width(ui.painter(), &of.name, 13.0, W::Medium).min(150.0) + 70.0).round();
    let b = Rect::from_min_size(pos2(t.right() - w, t.center().y - 16.0), vec2(w, 32.0));
    let h = hit(ui, s, b, "whose", &format!("Friends of {}", of.name), None);
    ui.painter().rect_filled(b, 8.0, mix(BTN, BTN_HOVER, h.hot));
    face(ui.painter(), pos2(b.left() + 19.0, b.center().y), 22.0, of.pic.as_ref(), 1.0);
    label(ui.painter(), pos2(b.left() + 38.0, b.center().y), L, &of.name, 13.0, W::Medium, TEXT, 150.0);
    icon(ui.painter(), pos2(b.right() - 16.0, b.center().y), ic::CHEVRONS_UP_DOWN, 13.0, MUTED);
    tip(ui, &h.r, "Whose friends to show");
    if h.clicked() { out.menu(ui, &h.r, ready.iter().filter_map(|i| s.account(*i)).map(|a| item(if a.id == of.id { ic::CHECK } else { ic::USER }, &a.name, Act::FriendsOf(a.id)).face(a.id)).collect()); }
    if s.friends.busy { spinner(ui, pos2(b.left() - 24.0, b.center().y), 7.0, MUTED); }
    else if icon_button(ui, s, pos2(b.left() - 24.0, b.center().y), ic::REFRESH_CW, "Refresh").clicked() { out.acts.push(Act::LookForFriends(true)); }

    let mut q = std::mem::take(&mut s.find_friend);
    let r = line(ui, 38.0); field(ui, r, Some(ic::SEARCH), &mut q, "Search friends", "find"); space(ui, 16.0);
    s.find_friend = q;
    let s = &*s;
    let f = &s.friends;
    // friends move around, so look again every minute while somebody watches
    if let Some(seen) = f.seen && !f.busy && ui.input(|i| i.focused) {
        let left = seen + 60.0 - s.now;
        if left <= 0.0 { out.acts.push(Act::LookForFriends(false)); } else { ui.ctx().request_repaint_after_secs(left as f32); }
    }
    let say = |ui: &mut Ui, t: &str| { let r = card(ui, &[64.0])[0]; label(ui.painter(), pos2(r.left() + 16.0, r.center().y), L, t, 13.5, W::Regular, MUTED, r.width() - 32.0); r };
    if let Some(e) = &f.fail {
        let r = say(ui, &format!("{e}."));
        if link(ui, s, pos2(r.right() - 16.0, r.center().y), "Try again", false, ACCENT).0 { out.acts.push(Act::LookForFriends(!f.loaded)); }
        if !f.loaded { return; }
        space(ui, 12.0);
    } else if !f.loaded { let r = line(ui, 200.0); return spinner(ui, r.center(), 10.0, MUTED); }
    if f.list.is_empty() { say(ui, &format!("{} has no friends on Roblox yet.", of.name)); return; }

    let [playing, online, offline] = s.sorted_friends();
    let mut want = vec![];
    if f.seen.is_none() {
        section(ui, &many(offline.len(), "friend"));
        people(ui, s, &offline, &mut want);
    } else {
        if playing.len() + online.len() + offline.len() == 0 { say(ui, "No friend matches your search."); }
        else if playing.is_empty() && s.find_friend.is_empty() { section(ui, "In a Game"); say(ui, "Nobody is in a game right now."); space(ui, 12.0); }
        if !playing.is_empty() {
            section(ui, &format!("In a Game · {}", playing.len()));
            let (here, team) = (s.here(), s.team().len());
            let rows = card(ui, &vec![60.0; playing.len()]);
            for (x, r) in playing.iter().zip(rows) {
                if !ui.is_rect_visible(r) { continue; }
                friend(ui, s, out, r, x, of.id, here.get(&x.at.server).map(Vec::as_slice).unwrap_or_default(), team);
                want.push(x.id);
            }
            space(ui, 18.0);
        }
        for (name, l) in [("Online", &online), ("Offline", &offline)] {
            if l.is_empty() { continue; }
            section(ui, &format!("{name} · {}", l.len()));
            people(ui, s, l, &mut want);
            space(ui, 18.0);
        }
    }
    want.retain(|i| !f.asked.contains(i));
    if !want.is_empty() { out.acts.push(Act::FriendFaces(want)); }
}
#[allow(clippy::too_many_arguments)]
fn friend(ui: &mut Ui, s: &State, out: &mut Out, r: Rect, x: &Friend, by: u64, here: &[u64], team: usize) {
    let y = r.center().y;
    let mid = r.left() + (r.width() * 0.4).round();
    let g = s.game(x.at.game);
    face(ui.painter(), pos2(r.left() + 32.0, y), 34.0, s.friends.pics.get(&x.id), 1.0);
    two(ui.painter(), Rect::from_min_max(pos2(r.left() + 62.0, r.top()), pos2(mid - 12.0, r.bottom())), &x.name, &format!("@{}", x.user), TEXT);
    let mut end = r.right() - 14.0;
    if x.at.server.is_empty() { end = label(ui.painter(), pos2(end - 2.0, y), R, "Joining is off", 12.5, W::Regular, MUTED, 110.0).left(); }
    else {
        let t = if team > 0 { format!("Join with {team}") } else { "Join".into() };
        let (go, left) = ui.push_id(x.id, |ui| button_at(ui, s, pos2(end, y), None, &t, if team > 0 { K::Main } else { K::Soft }, true)).inner;
        out.act(go, || Act::Launch { game: x.at.game, ids: None, to: Target::Friend { by, user: x.id, name: x.name.clone() } });
        end = left;
    }
    picture(ui.painter(), Rect::from_center_size(pos2(mid + 17.0, y), Vec2::splat(34.0)), g.and_then(|g| g.pic.as_ref()), 8.0, Color32::WHITE);
    let area = Rect::from_min_max(pos2(mid + 46.0, r.top()), pos2(end - 12.0, r.bottom()));
    let name = g.map_or("In a game", |g| g.name.as_str());
    if here.is_empty() { label(ui.painter(), area.left_center(), L, name, 13.5, W::Medium, TEXT2, area.width()); }
    else {
        label(ui.painter(), pos2(area.left(), y - 9.0), L, name, 13.5, W::Medium, TEXT2, area.width());
        label(ui.painter(), pos2(area.left(), y + 9.0), L, &format!("{} here", s.who(here)), 12.0, W::Regular, ACCENT, area.width());
    }
}
/// Friends who are not in a game, side by side.
fn people(ui: &mut Ui, s: &State, l: &[&Friend], want: &mut Vec<u64>) {
    let n = (ui.available_width() / 220.0).floor().max(2.0) as usize;
    let r = line(ui, l.len().div_ceil(n) as f32 * 52.0 + 8.0);
    ui.painter().rect_filled(r, RADIUS, CARD);
    let w = (r.width() - 8.0) / n as f32;
    for (i, x) in l.iter().enumerate() {
        let b = Rect::from_min_size(r.min + vec2(4.0 + (i % n) as f32 * w, 4.0 + (i / n) as f32 * 52.0), vec2(w, 52.0));
        if !ui.is_rect_visible(b) { continue; }
        want.push(x.id);
        let off = x.at.kind == At::Offline;
        face(ui.painter(), pos2(b.left() + 28.0, b.center().y), 30.0, s.friends.pics.get(&x.id), if off { 0.55 } else { 1.0 });
        let sub = if x.at.kind == At::Studio { "In Studio".into() } else { format!("@{}", x.user) };
        two(ui.painter(), Rect::from_min_max(pos2(b.left() + 53.0, b.top()), pos2(b.right() - 10.0, b.bottom())), &x.name, &sub, if off { MUTED } else { TEXT });
    }
}

fn settings(ui: &mut Ui, s: &mut State, out: &mut Out) {
    fn row(ui: &mut Ui, r: Rect, name: &str, sub: &str) -> Pos2 {
        let area = Rect::from_min_max(pos2(r.left() + 16.0, r.top()), pos2(r.right() - 230.0, r.bottom()));
        if sub.is_empty() { label(ui.painter(), area.left_center(), L, name, 13.5, W::Medium, TEXT, area.width()); } else { two(ui.painter(), area, name, sub, TEXT); }
        pos2(r.right() - 16.0, r.center().y)
    }
    macro_rules! toggle { ($r:expr, $name:expr, $sub:expr, $f:ident) => { let p = row(ui, $r, $name, $sub); if switch(ui, s, p, s.settings.$f, $name) { s.settings.$f = !s.settings.$f; } } }
    match s.set {
        SetPage::General => {
            title(ui, "General");
            section(ui, "Window");
            let r = card(ui, &[48.0, 58.0, 48.0]);
            toggle!(r[0], if MAC { "Open at login" } else { "Start with Windows" }, "", autostart);
            toggle!(r[1], "Keep running when closed", if MAC { "Closing hides the app in the menu bar" } else { "Closing hides the app next to the clock" }, tray);
            toggle!(r[2], "Less motion", "", calm);
            space(ui, 20.0);
            section(ui, "Sound");
            let r = card(ui, &[48.0, 48.0, 52.0]);
            toggle!(r[0], "Click sounds", "", sounds);
            let p = row(ui, r[1], "Volume", "");
            if slider(ui, p, &mut s.settings.volume, 0, 100, 5, "%", "Volume") { s.sound(Kind::Click); }
            let p = row(ui, r[2], "Click style", "");
            if let Some(c) = choice(ui, s, p, s.settings.click, &[(Style::Soft, "Soft"), (Style::Deep, "Deep"), (Style::Crisp, "Crisp")]) { s.settings.click = c; s.sound(Kind::Click); }
        }
        SetPage::Launching => {
            title(ui, "Launching");
            section(ui, "Several Accounts");
            let r = card(ui, &[58.0, 58.0, 58.0]);
            toggle!(r[0], "Several Roblox windows", "At your own risk, a Roblox update can break it", multi);
            toggle!(r[1], "Join the same server", "The others follow the first account", same_server);
            let p = row(ui, r[2], "Pause between starts", "Raise it if windows fail to open");
            slider(ui, p, &mut s.settings.delay, 1, 20, 1, " s", "Pause between starts");
            space(ui, 20.0);
            let other = match &s.back { Some(b) => b.launcher.as_ref().map(|l| l.0.clone()), None => Some("TurtleStrap".into()) };
            if let Some(name) = other {
                section(ui, "Roblox");
                let r = card(ui, &[58.0]);
                let p = row(ui, r[0], "Start with", &format!("{name} keeps your settings and mods"));
                if let Some(v) = choice(ui, s, p, s.settings.launcher, &[(true, name.as_str()), (false, "Roblox")]) { s.settings.launcher = v; }
            }
        }
        SetPage::Privacy => {
            title(ui, "Privacy");
            section(ui, "Your Sign-Ins");
            let r = card(ui, &[58.0, 58.0, 58.0]);
            row(ui, r[0], if MAC { "Stay on this Mac" } else { "Stay on this PC" }, if MAC { "Encrypted with your keychain, useless on another computer" } else { "Encrypted by Windows, useless on another computer" });
            row(ui, r[1], "Your Roblox password is never saved", "You type it on the real Roblox page");
            row(ui, r[2], "Never share a cookie", "It opens the whole account without a password");
            space(ui, 20.0);
            section(ui, "Export");
            let r = card(ui, &[58.0]);
            let p = row(ui, r[0], "Export password", if s.locked { "Set. Export is on the Accounts page" } else { "Locks the file when you export your accounts" });
            out.act(button_at(ui, s, p, None, if s.locked { "Change" } else { "Set password" }, K::Soft, true).0, || Act::Ask(Dialog::Password { one: String::new(), two: String::new() }));
            space(ui, 20.0);
            section(ui, "Clean Up");
            let r = card(ui, &[58.0]);
            let p = row(ui, r[0], "Remove all accounts", "Only from this app, the Roblox accounts stay");
            let ids: Vec<u64> = s.accounts.iter().map(|a| a.id).collect();
            out.act(button_at(ui, s, p, None, "Remove all", K::Danger, !ids.is_empty()).0, || Act::Ask(Dialog::Remove(ids)));
        }
        SetPage::About => {
            title(ui, "About");
            section(ui, crate::NAME);
            let r = card(ui, &[42.0, 42.0, 42.0]);
            fact(ui, r[0], "Version", env!("CARGO_PKG_VERSION"), TEXT);
            fact(ui, r[1], "Written in", "Rust", TEXT);
            fact(ui, r[2], "Font and icons", "Geist, Lucide", TEXT);
            let r = line(ui, 36.0);
            label(ui.painter(), pos2(r.left(), r.center().y), L, "Not made by or connected to Roblox Corporation.", 12.0, W::Regular, MUTED, r.width());
        }
    }
}
