//! Everything that floats: menu, dialogs, the launch bar and short messages.
use crate::{export::SHORTEST, ic, launch::Target, pages::Out, state::*, theme::*, web::Fail, widgets::*};
use eframe::egui::*;

/// Last contents of things that are fading out.
#[derive(Default)]
pub struct Ghosts { dialog: Option<Dialog>, launch: Option<Launch> }

fn panel(p: &Painter, r: Rect, radius: f32) {
    p.add(epaint::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, radius));
    p.rect(r, radius, FLOAT, Stroke::new(1.0, EDGE), StrokeKind::Inside);
}

pub fn show(ui: &mut Ui, s: &mut State, g: &mut Ghosts, main: Rect, out: &mut Out) {
    dock(ui, s, g, main, out);
    toasts(ui, s, main, out);
    dialog(ui, s, g, out);
    menu(ui, s, out);
}

fn dock(ui: &mut Ui, s: &State, g: &mut Ghosts, main: Rect, out: &mut Out) {
    let on = s.launch.is_some();
    if on { g.launch.clone_from(&s.launch); }
    let t = ui.ctx().animate_bool_with_time(Id::unique("dock"), on, if s.settings.calm { 0.0 } else if on { 0.34 } else { 0.18 });
    let Some(l) = g.launch.clone().filter(|_| t > 0.0) else { return };
    let w = (main.width() - 40.0).min(520.0);
    let y = main.bottom() - 84.0 + if on { (1.0 - spring(t)) * 26.0 } else { (1.0 - t) * 14.0 };
    let r = Rect::from_min_size(pos2((main.center().x - w / 2.0).round(), y), vec2(w, 64.0));
    Area::new(Id::unique("dock area")).order(Order::Middle).fixed_pos(r.min).constrain(false).interactable(on).show(ui.ctx(), |ui| {
        ui.set_opacity(t.min(1.0));
        ui.allocate_space(r.size());
        panel(ui.painter(), r, 14.0);
        let (name, pic) = s.game(l.game).map_or(("a private server", None), |g| (g.name.as_str(), g.pic.as_ref()));
        picture(ui.painter(), Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(40.0)), pic, 9.0, Color32::WHITE);
        let n = l.ids.len();
        let mut x = r.right() - 14.0;
        if l.over.is_none() {
            let (stop, left) = button_at(ui, s, pos2(x, r.center().y), None, "Stop", K::Soft, true);
            if stop { out.acts.push(Act::Stop); }
            x = left - 16.0;
        } else { icon(ui.painter(), pos2(x - 14.0, r.center().y), ic::CHECK, 18.0, ACCENT); x -= 40.0; }
        let shown = if n > 6 { 5 } else { n };
        if n > shown { x = label(ui.painter(), pos2(x, r.center().y), R, &format!("+{}", n - shown), 12.0, W::Medium, MUTED, 60.0).left() - 8.0; }
        for (i, id) in l.ids.iter().enumerate().take(shown).rev() {
            let c = pos2(x - 14.0, r.center().y);
            let Some(a) = s.account(*id) else { continue };
            face(ui.painter(), c, 26.0, a.pic.as_ref(), if i > l.done { 0.35 } else { 1.0 });
            if i < l.done { ui.painter().circle_stroke(c, 15.0, Stroke::new(1.5, if l.bad.contains(id) { RED } else { ACCENT })); } else if i == l.done { spinner(ui, c, 15.0, TEXT); }
            x -= 36.0;
        }
        let (a, b) = if l.over.is_some() { (format!("{} in {name}", many(n - l.bad.len(), "account")), if l.bad.is_empty() { "All windows are open".into() } else { format!("{} did not start", l.bad.len()) }) } else { (format!("Joining {name}"), format!("{} of {n} started", l.done - l.bad.len())) };
        two(ui.painter(), Rect::from_min_max(pos2(r.left() + 66.0, r.top()), pos2(x - 6.0, r.bottom())), &a, &b, TEXT);
    });
}

fn toasts(ui: &mut Ui, s: &mut State, main: Rect, out: &mut Out) {
    let up = ui.ctx().animate_bool_with_time(Id::unique("toast up"), s.launch.is_some(), 0.2) * 78.0;
    let mut y = main.bottom() - 20.0 - up;
    let mut used = None;
    for t in s.toasts.iter().rev() {
        let a = ((s.now - t.born) / 0.26) as f32;
        let gone = (((s.now - t.until) / 0.18) as f32).clamp(0.0, 1.0);
        let show = if s.settings.calm { 1.0 } else { ease(a) } * (1.0 - gone);
        if a < 1.0 || gone > 0.0 { ui.ctx().request_repaint(); }
        let p = ui.painter().clone();
        let tw = width(&p, &t.text, 13.0, W::Medium).min(320.0);
        let w = tw + 32.0 + if t.act.is_some() { 48.0 } else { 0.0 };
        let r = Rect::from_min_size(pos2(main.right() - 20.0 - w, y - 40.0 + (1.0 - show) * 8.0), vec2(w, 40.0));
        Area::new(Id::unique(("toast", t.id))).order(Order::Middle).fixed_pos(r.min).constrain(false).show(ui.ctx(), |ui| {
            ui.set_opacity(show);
            ui.allocate_space(r.size());
            panel(ui.painter(), r, 11.0);
            label(ui.painter(), pos2(r.left() + 16.0, r.center().y), L, &t.text, 13.0, W::Medium, TEXT, 320.0);
            if let Some(act) = &t.act && link(ui, s, pos2(r.right() - 16.0, r.center().y), "Undo", false, ACCENT).0 { out.acts.push(act.clone()); used = Some(t.id); }
        });
        y -= 48.0;
    }
    if let Some(id) = used { s.toasts.retain(|t| t.id != id); }
}

fn menu(ui: &mut Ui, s: &mut State, out: &mut Out) {
    let Some(mut m) = s.menu.take() else { return };
    let id = Id::unique("menu");
    if m.fresh { ui.ctx().animate_bool_with_time(id, false, 0.0); }
    let t = ui.ctx().animate_bool_with_time(id, m.open, if s.settings.calm { 0.0 } else if m.open { 0.16 } else { 0.1 });
    if !m.open && t <= 0.0 { return; }
    let e = ease(t);
    let p = ui.painter().clone();
    let w = m.items.iter().map(|i| width(&p, &i.text, 13.0, W::Medium)).fold(130.0, f32::max).min(230.0) + 58.0;
    let h = m.items.iter().map(|i| 32.0 + if i.line { 9.0 } else { 0.0 }).sum::<f32>() + 10.0;
    let screen = ui.ctx().content_rect().shrink(8.0);
    let x = (if m.right { m.x - w } else { m.x }).clamp(screen.left(), screen.right() - w);
    let up = m.y + h > screen.bottom();
    let y = if up { (m.top - h).max(screen.top()) } else { m.y };
    let r = Rect::from_min_size(pos2(x, y + (1.0 - e) * if up { 6.0 } else { -6.0 }), vec2(w, h));
    let area = Area::new(id.with("area")).order(Order::Foreground).fixed_pos(pos2(0.0, 0.0)).constrain(false).interactable(m.open).show(ui.ctx(), |ui| {
        let all = ui.ctx().content_rect();
        let back = ui.interact(all, id.with("back"), Sense::click());
        ui.set_opacity(e);
        ui.set_clip_rect(all);
        panel(ui.painter(), r, 12.0);
        ui.interact(r, id.with("panel"), Sense::click());
        let mut top = r.top() + 5.0;
        for (n, i) in m.items.iter().enumerate() {
            if i.line { ui.painter().hline(r.x_range().shrink(12.0), top + 4.0, Stroke::new(1.0, EDGE)); top += 9.0; }
            let b = Rect::from_min_size(pos2(r.left() + 5.0, top), vec2(w - 10.0, 32.0));
            top += 32.0;
            let h = hit(ui, s, b, ("item", n), &i.text, None);
            let c = if i.danger { RED } else { mix(TEXT2, TEXT, h.hot) };
            ui.painter().rect_filled(b, 8.0, Color32::WHITE.gamma_multiply(0.07 * h.hot));
            if let Some(a) = i.face.and_then(|a| s.account(a)) { face(ui.painter(), pos2(b.left() + 18.0, b.center().y), 22.0, a.pic.as_ref(), 1.0); }
            else { match i.game.and_then(|g| s.game(g)) {
                Some(g) => picture(ui.painter(), Rect::from_center_size(pos2(b.left() + 18.0, b.center().y), Vec2::splat(20.0)), g.pic.as_ref(), 5.0, Color32::WHITE),
                None => icon(ui.painter(), pos2(b.left() + 18.0, b.center().y), i.icon, 15.0, c),
            } }
            label(ui.painter(), pos2(b.left() + 38.0, b.center().y), L, &i.text, 13.0, W::Medium, c, w - 58.0);
            if h.clicked() { out.acts.push(i.act.clone()); m.open = false; }
        }
        if !m.fresh && (back.clicked() || back.secondary_clicked()) { m.open = false; }
    });
    if m.open { ui.memory_mut(|x| x.set_modal_layer(area.response.layer_id)); }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) { m.open = false; }
    m.fresh = false;
    ui.ctx().request_repaint();
    s.menu = Some(m);
}

// ---------- dialogs ----------
fn dialog(ui: &mut Ui, s: &mut State, g: &mut Ghosts, out: &mut Out) {
    let id = Id::unique("dialog");
    let open = s.dialog.is_some();
    let t = ui.ctx().animate_bool_with_time(id, open, if s.settings.calm { 0.0 } else if open { 0.22 } else { 0.14 });
    let mut d = if open { s.dialog.take() } else if t > 0.0 { g.dialog.clone() } else { return g.dialog = None };
    let Some(cur) = &mut d else { return };
    let first = g.dialog.is_none();
    let e = ease(t);
    let screen = ui.ctx().content_rect();
    let (w, h) = if matches!(cur, Dialog::Servers { .. }) { ((screen.width() - 48.0).min(640.0), (screen.height() - 48.0).min(620.0)) } else { (420.0, height(s, cur)) };
    let r = Rect::from_center_size(screen.center() + vec2(0.0, (1.0 - e) * 10.0), vec2(w, h));
    let r = Rect::from_min_size(pos2(r.left().round(), r.top().round()), r.size());
    let mut close = false;
    let area = Area::new(id.with("area")).order(Order::Foreground).fixed_pos(pos2(0.0, 0.0)).constrain(false).interactable(open).show(ui.ctx(), |ui| {
        ui.set_opacity(e);
        ui.set_clip_rect(screen);
        let back = ui.interact(screen, id.with("back"), Sense::click());
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
        panel(ui.painter(), r, 16.0);
        ui.interact(r, id.with("panel"), Sense::click());
        let busy = matches!(cur, Dialog::Add { busy: Some(_), .. } | Dialog::Import { busy: true, .. });
        if icon_button(ui, s, pos2(r.right() - 30.0, r.top() + 32.0), ic::X, "Close dialog").clicked() && !busy { close = true; }
        let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(20.0, 18.0))).id_salt("body"));
        let mut foot = Foot { y: r.bottom() - 36.0, x: r.right() - 20.0, left: r.left() + 20.0 };
        close |= body(&mut c, s, cur, first && open, &mut foot, out);
        if back.clicked() && !busy { close = true; }
        if !busy && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) { close = true; }
    });
    if open {
        ui.memory_mut(|m| m.set_modal_layer(area.response.layer_id));
        g.dialog.clone_from(&d);
        if !close { s.dialog = d; } else { ui.ctx().request_repaint(); }
    }
}
struct Foot { y: f32, x: f32, left: f32 }
impl Foot {
    fn button(&mut self, ui: &mut Ui, s: &State, i: Option<char>, text: &str, k: K, on: bool) -> bool {
        let (go, x) = button_at(ui, s, pos2(self.x, self.y), i, text, k, on);
        self.x = x - 8.0; go
    }
}
fn height(s: &State, d: &Dialog) -> f32 {
    let g = if s.groups.is_empty() { 0.0 } else { 62.0 };
    match d {
        Dialog::Add { again: Some(_), .. } => 176.0,
        Dialog::Add { paste: false, .. } => 236.0 + g,
        Dialog::Add { .. } => 348.0 + g,
        Dialog::Edit { .. } => 196.0 + g,
        Dialog::Group { .. } => 196.0,
        Dialog::Join { .. } | Dialog::Servers { .. } | Dialog::Import { .. } => 206.0,
        Dialog::Password { .. } => 290.0,
        Dialog::Export { .. } => if !s.locked { 176.0 } else if s.team().is_empty() { 200.0 } else { 242.0 },
        Dialog::Remove(_) | Dialog::LogOut(_) => 206.0,
    }
}
fn head(ui: &mut Ui, text: &str) { let r = line(ui, 28.0); label(ui.painter(), r.left_center(), L, text, 16.0, W::Semi, TEXT, r.width() - 40.0); space(ui, 12.0); }
fn small(ui: &mut Ui, text: &str) { let r = line(ui, 18.0); label(ui.painter(), r.left_center(), L, text, 12.5, W::Medium, TEXT2, r.width()); space(ui, 6.0); }
fn note(ui: &mut Ui, text: &str, color: Color32) { let r = line(ui, 18.0); label(ui.painter(), r.left_center(), L, text, 12.5, W::Regular, color, r.width()); }
fn groups(ui: &mut Ui, s: &State, now: &mut String) {
    if s.groups.is_empty() { return; }
    space(ui, 14.0); small(ui, "Group");
    let r = line(ui, 28.0);
    let mut x = r.left();
    for g in std::iter::once("").chain(s.groups.iter().map(String::as_str)) {
        let name = if g.is_empty() { "None" } else { g };
        let w = (width(ui.painter(), name, 12.5, W::Medium) + 22.0).round();
        if x + w > r.right() { break; }
        let b = Rect::from_min_size(pos2(x, r.top()), vec2(w, 28.0));
        if chip(ui, s, b, ("pick", g), name, &format!("Group {name}"), g == now) { *now = g.into(); }
        x += w + 6.0;
    }
}
fn chip(ui: &mut Ui, s: &State, b: Rect, id: impl std::hash::Hash + std::fmt::Debug, name: &str, says: &str, on: bool) -> bool {
    let h = hit(ui, s, b, id, says, None);
    let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, 0.14);
    ui.painter().rect_filled(b, 14.0, mix(mix(ACTIVE, BTN_HOVER, h.hot), TEXT, t));
    label(ui.painter(), b.center(), C, name, 12.5, W::Medium, mix(TEXT2, BG, t), b.width());
    h.clicked()
}
fn input(ui: &mut Ui, i: Option<char>, v: &mut String, hint: &str, first: bool) -> bool { input_as(ui, i, v, hint, first, "dialog field") }
fn input_as(ui: &mut Ui, i: Option<char>, v: &mut String, hint: &str, first: bool, id: &str) -> bool {
    let r = line(ui, 38.0);
    let f = field(ui, r, i, v, hint, id);
    if first { f.request_focus(); }
    space(ui, 6.0);
    f.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

/// Draws one dialog. Returns true when it should close.
fn body(ui: &mut Ui, s: &mut State, d: &mut Dialog, first: bool, f: &mut Foot, out: &mut Out) -> bool {
    match d {
        Dialog::Add { again, group, paste, text, busy } => {
            let old = again.and_then(|i| s.account(i)).map(|a| a.name.clone());
            head(ui, &old.as_ref().map_or("Add account".into(), |n| format!("Sign in {n} again")));
            let working = busy.is_some();
            if old.is_none() {
                let r = line(ui, 60.0);
                for (n, (i, name, sub)) in [(ic::GLOBE, "Sign in", "On the Roblox page"), (ic::COOKIE, "Paste cookies", "One or many at once")].into_iter().enumerate() {
                    let b = Rect::from_min_size(pos2(r.left() + n as f32 * (r.width() / 2.0 + 4.0), r.top()), vec2(r.width() / 2.0 - 4.0, 60.0));
                    let on = *paste == (n == 1);
                    let h = hit(ui, s, b, ("way", n), name, None);
                    let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, 0.16);
                    ui.painter().rect(b, 11.0, mix(mix(FLOAT, ACTIVE, h.hot), BTN, t), Stroke::new(1.0, mix(EDGE, Color32::from_rgb(120, 120, 120), t)), StrokeKind::Inside);
                    icon(ui.painter(), pos2(b.left() + 24.0, b.center().y), i, 18.0, mix(MUTED, TEXT, t));
                    two(ui.painter(), Rect::from_min_max(pos2(b.left() + 46.0, b.top()), pos2(b.right() - 6.0, b.bottom())), name, sub, mix(TEXT2, TEXT, t));
                    if h.clicked() && !working { *paste = n == 1; }
                }
                space(ui, 14.0);
            }
            let (good, wrong) = read_cookies(text);
            if *paste {
                small(ui, "One cookie per line");
                let r = line(ui, 96.0);
                let bad = wrong > 0;
                let focus = ui.memory(|m| m.has_focus(Id::unique("cookies")));
                ui.painter().rect(r, 9.0, CARD, Stroke::new(1.0, if bad { RED } else if focus { Color32::from_rgb(92, 92, 92) } else { EDGE }), StrokeKind::Inside);
                let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 9.0))).id_salt("cookies"));
                ScrollArea::both().auto_shrink(false).show(&mut c, |ui| ui.add(TextEdit::multiline(text).id(Id::unique("cookies")).frame(Frame::NONE).margin(Margin::ZERO).font(font(12.5, W::Regular)).text_color(TEXT)
                    .hint_text(RichText::new("_|WARNING:-DO-NOT-SHARE-THIS…").font(font(12.5, W::Regular)).color(MUTED)).desired_rows(5).desired_width(f32::INFINITY)));
                space(ui, 8.0);
                if working { note(ui, "Asking Roblox whose cookies these are…", TEXT2); }
                else if bad { note(ui, &format!("{} not look like a cookie and will be skipped.", if wrong == 1 { "1 line does".into() } else { format!("{wrong} lines do") }), RED); }
                else if good.is_empty() { note(ui, "Only paste cookies of your own accounts.", MUTED); }
                else { note(ui, &format!("{} found.", many(good.len(), "cookie")), MUTED); }
            } else if working { note(ui, "Sign in on the Roblox page that just opened.", TEXT2); }
            else { note(ui, "This app never sees your password.", MUTED); }
            if old.is_none() { groups(ui, s, group); }
            let label = if working { "Working…".into() } else if !*paste { "Open sign-in window".into() } else if !good.is_empty() { format!("Add {}", many(good.len(), "account")) } else { "Add accounts".into() };
            if f.button(ui, s, None, &label, K::Main, !working && (!*paste || !good.is_empty())) { *busy = Some(s.now); out.acts.push(if *paste { Act::Paste(good) } else { Act::SignIn }); }
            if old.is_none() && !working {
                let w = button_width(ui.painter(), None, "Import file");
                if button_at(ui, s, pos2(f.left + w.round(), f.y), None, "Import file", K::Soft, true).0 { out.acts.push(Act::Pick(Pick::Open)); return true; }
            }
            if working && *paste { return false; }
            let cancel = f.button(ui, s, None, "Cancel", K::Soft, true);
            if cancel && working { out.acts.push(Act::StopSignIn); }
            cancel
        }
        Dialog::Edit { id, name, group } => {
            let user = s.account(*id).map(|a| a.user.clone()).unwrap_or_default();
            head(ui, &format!("Edit {user}"));
            small(ui, "Nickname, only you see it");
            let enter = input(ui, None, name, &user, first);
            groups(ui, s, group);
            if f.button(ui, s, None, "Save", K::Main, true) || enter {
                if let Some(a) = s.accounts.iter_mut().find(|a| a.id == *id) { a.name = if name.trim().is_empty() { user } else { name.trim().into() }; a.group.clone_from(group); }
                return true;
            }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Group { old, name } => {
            head(ui, if old.is_some() { "Edit group" } else { "New group" });
            small(ui, "Name");
            let enter = input(ui, None, name, "Farm", first);
            let n = name.trim().to_owned();
            let taken = old.as_ref() != Some(&n) && s.groups.contains(&n);
            if taken { note(ui, "There is already a group with this name.", RED); }
            let ok = !n.is_empty() && !taken;
            if (f.button(ui, s, None, if old.is_some() { "Save" } else { "Create" }, K::Main, ok) || enter) && ok {
                if let Some(o) = old {
                    for g in &mut s.groups { if g == o { g.clone_from(&n); } }
                    for a in &mut s.accounts { if a.group == *o { a.group.clone_from(&n); } }
                } else { s.groups.push(n.clone()); }
                out.acts.push(Act::Filter(Filter::Group(n)));
                return true;
            }
            if let Some(o) = old {
                let w = button_width(ui.painter(), None, "Delete group");
                if button_at(ui, s, pos2(f.left + w.round(), f.y), None, "Delete group", K::Danger, true).0 { out.acts.push(Act::DropGroup(o.clone())); return true; }
            }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Servers { game, text } => servers(ui, s, *game, text, f, out),
        Dialog::Join { text } => {
            head(ui, "Join by link");
            small(ui, "Game or private server link");
            let enter = input(ui, Some(ic::LINK), text, "roblox.com/games/…", first);
            let v = text.trim();
            let to = read_link(v, None);
            let team = s.team().len();
            if !v.is_empty() && to.is_none() { note(ui, "That does not look like a full link.", RED); } else { note(ui, &if team > 0 { format!("Joins with the {} you selected.", many(team, "account")) } else { "Select players in the Games tab first.".into() }, MUTED); }
            let go = f.button(ui, s, None, "Join", K::Main, to.is_some() && team > 0) || enter;
            if let Some((game, to)) = to.filter(|_| go && team > 0) { out.acts.push(Act::Launch { game, ids: None, to }); return true; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Password { one, two } => {
            head(ui, if s.locked { "Change export password" } else { "Set export password" });
            small(ui, "Password");
            input_as(ui, None, one, "", first, "secret one");
            space(ui, 4.0); small(ui, "Again");
            let enter = input_as(ui, None, two, "", false, "secret two");
            let long = one.chars().count() >= SHORTEST;
            let same = one == two;
            if !one.is_empty() && !long { note(ui, &format!("Use at least {SHORTEST} characters."), RED); }
            else if !two.is_empty() && !same { note(ui, "The two passwords are different.", RED); }
            else { note(ui, if s.locked { "Older files keep the password they were made with." } else { "Without it nobody can open the file, not even you." }, MUTED); }
            let ok = long && same;
            if (f.button(ui, s, None, "Save", K::Main, ok) || enter) && ok { out.acts.push(Act::SetPassword(std::mem::take(one))); two.clear(); return true; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Export { all } => {
            head(ui, "Export accounts");
            if !s.locked {
                note(ui, "Set a password first. It locks the file.", TEXT2);
                note(ui, "You only have to do this once.", MUTED);
                if f.button(ui, s, None, "Set password", K::Main, true) { out.acts.push(Act::Set(SetPage::Privacy)); out.acts.push(Act::Ask(Dialog::Password { one: String::new(), two: String::new() })); return true; }
                return f.button(ui, s, None, "Cancel", K::Soft, true);
            }
            let (ready, team) = (s.ready(), s.team());
            if team.is_empty() { *all = true; } else {
                let r = line(ui, 28.0);
                let mut x = r.left();
                for (v, name) in [(true, format!("All {}", ready.len())), (false, format!("{} selected", team.len()))] {
                    let w = (width(ui.painter(), &name, 12.5, W::Medium) + 22.0).round();
                    if chip(ui, s, Rect::from_min_size(pos2(x, r.top()), vec2(w, 28.0)), ("export", v), &name, &format!("Export {name}"), *all == v) { *all = v; }
                    x += w + 6.0;
                }
                space(ui, 14.0);
            }
            let ids = if *all { ready } else { team };
            note(ui, "The file holds the sign-ins, locked with your password.", TEXT2);
            note(ui, "Never send both to anyone. Together they open every account in it.", RED);
            let out_now = s.accounts.iter().filter(|a| a.out).count();
            if *all && out_now > 0 { note(ui, &format!("{} signed out and cannot be exported.", if out_now == 1 { "1 account is".into() } else { format!("{out_now} accounts are") }), MUTED); }
            if f.button(ui, s, None, &format!("Export {}", many(ids.len(), "account")), K::Main, !ids.is_empty()) { out.acts.push(Act::Pick(Pick::Save(ids))); return true; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Import { file, password, wrong, busy } => {
            head(ui, "Import accounts");
            small(ui, "Password of the file");
            let before = password.len();
            let enter = input_as(ui, None, password, "", first, "secret import");
            if password.len() != before { wrong.clear(); }
            if *busy { note(ui, "Asking Roblox which sign-ins still work…", TEXT2); }
            else if !wrong.is_empty() { note(ui, wrong, RED); }
            else { note(ui, &file.file_name().unwrap_or_default().to_string_lossy(), MUTED); }
            let ok = !*busy && !password.is_empty();
            if (f.button(ui, s, None, if *busy { "Working…" } else { "Import" }, K::Main, ok) || enter) && ok { *busy = true; out.acts.push(Act::Import(file.clone(), password.clone())); }
            if *busy { return false; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::Remove(ids) | Dialog::LogOut(ids) if ids.is_empty() => true,
        Dialog::Remove(ids) => {
            if sure(ui, s, ids, "Remove", "They leave this app. The Roblox accounts stay.", f) { out.acts.push(Act::Remove(ids.clone())); return true; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
        Dialog::LogOut(ids) => {
            if sure(ui, s, ids, "Log out", "This ends the Roblox session. They stay in your list.", f) { out.acts.push(Act::LogOut(ids.clone())); return true; }
            f.button(ui, s, None, "Cancel", K::Soft, true)
        }
    }
}
/// All public servers of a game, with small pictures of who is in there.
fn servers(ui: &mut Ui, s: &State, game: u64, text: &mut String, f: &mut Foot, out: &mut Out) -> bool {
    const ROW: f32 = 64.0;
    let v = &s.servers;
    let team = s.team().len();
    let to = read_link(text.trim(), Some(game)).filter(|(_, t)| *t != Target::Any);
    let mut join = None;

    let r = line(ui, 44.0);
    let name = s.game(game).map_or("this game", |g| g.name.as_str());
    label(ui.painter(), pos2(r.left(), r.top() + 14.0), L, &format!("Servers in {name}"), 16.0, W::Semi, TEXT, r.width() - 80.0);
    let (say, color) = if !text.trim().is_empty() && to.is_none() { ("That does not look like a full link or server ID.".into(), RED) }
        else if team > 0 { (format!("Joins with the {} you selected.", many(team, "account")), MUTED) } else { ("Select players in the Games tab first.".into(), WARN) };
    label(ui.painter(), pos2(r.left(), r.top() + 36.0), L, &say, 12.5, W::Regular, color, r.width() - 80.0);
    if icon_button(ui, s, pos2(r.right() - 44.0, r.top() + 14.0), ic::REFRESH_CW, "Refresh").clicked() { out.acts.push(Act::NewServers); }
    space(ui, 12.0);
    let r = line(ui, 32.0);
    if switch(ui, s, pos2(r.left() + 36.0, r.center().y), v.order.1, "Hide full servers") { out.acts.push(Act::Order((v.order.0, !v.order.1))); }
    label(ui.painter(), pos2(r.left() + 46.0, r.center().y), L, "Hide full servers", 13.0, W::Medium, TEXT2, 200.0);
    if let Some(few) = choice(ui, s, r.right_center(), v.order.0, &[(false, "Most players"), (true, "Fewest players")]) { out.acts.push(Act::Order((few, v.order.1))); }
    space(ui, 12.0);

    let top = ui.available_rect_before_wrap().top();
    let area = Rect::from_min_max(pos2(f.left, top), pos2(f.x, f.y - 33.0));
    let none = Page::default();
    let page = v.pages.get(&v.order).unwrap_or(&none);
    let n = page.list.len();
    let tail = !page.done || page.next.is_some() || v.fail.is_some();
    // what is going on below the list, or in its middle while it is empty
    let status = |ui: &mut Ui, c: Pos2, out: &mut Out| {
        if let Some(e) = &v.fail {
            let t = if *e == Fail::SignedOut { "Add an account to see the servers".into() } else { e.to_string() };
            label(ui.painter(), c - vec2(0.0, 10.0), C, &t, 13.0, W::Medium, TEXT2, area.width());
            let w = width(ui.painter(), "Try again", 12.5, W::Medium);
            if link(ui, s, c + vec2(w / 2.0, 12.0), "Try again", false, ACCENT).0 { out.acts.push(Act::MoreServers); }
        } else if let Some(t) = v.again {
            label(ui.painter(), c, C, &format!("Roblox needs a short break. {} in {} s", if n > 0 { "More" } else { "Servers" }, (t - s.now).ceil().max(1.0)), 13.0, W::Medium, MUTED, area.width());
            ui.ctx().request_repaint_after_secs(0.25);
        } else {
            spinner(ui, c, 9.0, MUTED);
            if !v.busy.contains(&v.order) { out.acts.push(Act::MoreServers); }
        }
    };
    if n == 0 {
        if tail { status(ui, area.center(), out); } else { label(ui.painter(), area.center(), C, if v.order.1 { "No server with room right now" } else { "No public servers right now" }, 13.0, W::Medium, MUTED, area.width()); }
    } else {
        let here = s.here();
        let mut want = vec![];
        let mut c = ui.new_child(UiBuilder::new().max_rect(area).id_salt(("servers", v.order)));
        ScrollArea::vertical().auto_shrink(false).show_rows(&mut c, ROW, n + usize::from(tail), |ui, rows| for i in rows {
            let r = line(ui, ROW);
            let Some(x) = page.list.get(i) else { status(ui, r.center(), out); continue };
            let b = Rect::from_min_max(r.min, pos2(r.right() - 8.0, r.bottom() - 6.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(b).id_salt(&x.id));
            let (y, p) = (b.center().y, ui.painter().clone());
            p.rect_filled(b, RADIUS, CARD);
            let shown = x.playing.min(5) as usize;
            for k in 0..shown {
                let c = pos2(b.left() + 28.0 + k as f32 * 22.0, y);
                let t = x.tokens.get(k);
                if let Some(t) = t && !v.faces.contains_key(t) { want.push(t.clone()); }
                p.circle_filled(c, 17.0, CARD);
                face(&p, c, 30.0, t.and_then(|t| v.faces.get(t)?.as_ref()), 1.0);
            }
            let more = x.playing as usize - shown;
            if more > 0 { label(&p, pos2(b.left() + 28.0 + shown as f32 * 22.0, y), L, &format!("+{more}"), 12.5, W::Medium, MUTED, 40.0); }

            let mine = here.get(&x.id);
            let left = x.max.saturating_sub(x.playing);
            let (sub, color) = match mine {
                Some(l) => (format!("{} here", s.who(l)), ACCENT),
                None if left == 0 => ("Full".into(), MUTED),
                None => (format!("{left} free"), if (left as usize) < team { WARN } else { MUTED }),
            };
            let at = b.left() + 186.0;
            label(&p, pos2(at, y - 9.0), L, &format!("{} of {}", x.playing, x.max), 13.5, W::Semi, TEXT, 110.0);
            label(&p, pos2(at, y + 9.0), L, &sub, 12.0, W::Regular, color, 110.0);
            let (go, x0) = button_at(&mut ui, s, pos2(b.right() - 14.0, y), None, "Join", K::Soft, team > 0 && left > 0);
            if go { join = Some((game, Target::Server(x.id.clone()))); }
            if x.ping > 0 { label(&p, pos2(x0 - 16.0, y), R, &format!("{} ms", x.ping), 12.5, W::Regular, MUTED, 60.0); }
            let bar = Rect::from_min_max(pos2(at + 116.0, y - 2.0), pos2(x0 - 84.0, y + 2.0));
            if bar.width() > 30.0 {
                p.rect_filled(bar, 2.0, BTN);
                let full = (x.playing as f32 / x.max.max(1) as f32).min(1.0);
                p.rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * full).max(4.0), 4.0)), 2.0, if mine.is_some() { ACCENT } else { TEXT2 });
            }
        });
        if !want.is_empty() { out.acts.push(Act::Faces(want)); }
    }

    let ok = to.is_some() && team > 0;
    let (go, x) = ui.push_id("link", |ui| button_at(ui, s, pos2(f.x, f.y), None, "Join link", K::Main, ok)).inner;
    let e = field(ui, Rect::from_min_max(pos2(f.left, f.y - 19.0), pos2(x - 10.0, f.y + 19.0)), Some(ic::LINK), text, "Or paste a private server link or server ID", "server field");
    let enter = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if ok && (go || enter) { join = to; }
    let Some((game, to)) = join else { return false };
    out.acts.push(Act::Launch { game, ids: None, to });
    true
}
fn sure(ui: &mut Ui, s: &State, ids: &[u64], verb: &str, text: &str, f: &mut Foot) -> bool {
    head(ui, &format!("{verb} {}?", s.who(ids)));
    let r = line(ui, 36.0);
    let mut x = r.left() + 17.0;
    for a in ids.iter().take(9).filter_map(|i| s.account(*i)) { ui.painter().circle_filled(pos2(x, r.center().y), 18.0, FLOAT); face(ui.painter(), pos2(x, r.center().y), 32.0, a.pic.as_ref(), 1.0); x += 25.0; }
    if ids.len() > 9 { label(ui.painter(), pos2(x, r.center().y), L, &format!("+{}", ids.len() - 9), 12.5, W::Medium, MUTED, 60.0); }
    space(ui, 12.0);
    note(ui, text, MUTED);
    f.button(ui, s, None, verb, K::Danger, true)
}
