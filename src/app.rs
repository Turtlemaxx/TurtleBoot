//! Window frame: title bar with tabs, sidebar, main area, shortcuts.
use crate::{MAC, ic, overlay::{self, Ghosts}, pages::{self, Out}, state::*, theme::*, widgets::*};
use eframe::egui::*;

#[derive(Default, Clone, Copy)]
struct Spring { x: f32, v: f32 }
impl Spring {
    fn to(&mut self, goal: f32, dt: f32) -> bool {
        for _ in 0..4 { let h = dt / 4.0; self.v += ((goal - self.x) * 520.0 - self.v * 36.0) * h; self.x += self.v * h; }
        if (goal - self.x).abs() < 0.05 && self.v.abs() < 1.0 { *self = Self { x: goal, v: 0.0 }; return false; }
        true
    }
}

pub struct App { pub s: State, ghosts: Ghosts, mark: Option<Spring>, page: String, since: f64 }

impl App {
    pub fn new(s: State) -> Self { Self { s, ghosts: Ghosts::default(), mark: None, page: String::new(), since: -9.0 } }

    pub fn show(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let now = ui.input(|i| i.time);
        if self.s.tick(now) { ui.ctx().request_repaint_after_secs(0.05); }
        self.keys(ui);
        let mut out = Out::default();
        ui.painter().rect_filled(full, 0.0, BG);
        self.top(ui, Rect::from_min_size(full.min, vec2(full.width(), TOP)), &mut out);

        let s = &mut self.s;
        let calm = s.settings.calm;
        let open = ease(ui.ctx().animate_bool_with_time(Id::unique("side"), s.side, if calm { 0.0 } else { 0.26 }));
        let open = if s.side { open } else { 1.0 - ease(1.0 - ui.ctx().animate_bool_with_time(Id::unique("side"), s.side, if calm { 0.0 } else { 0.26 })) };
        let body = Rect::from_min_max(pos2(full.left(), full.top() + TOP), full.max);
        let edge = body.left() + SIDE * open;
        if open > 0.0 {
            let r = Rect::from_min_max(pos2(edge - SIDE + 12.0, body.top()), pos2(edge - 12.0, body.bottom() - 12.0));
            let mut c = ui.new_child(UiBuilder::new().max_rect(r).id_salt(("side", format!("{:?}", s.tab))));
            c.set_clip_rect(Rect::from_min_max(body.min, pos2(edge, body.bottom())));
            c.set_opacity(open);
            pages::side(&mut c, s, &mut out);
        }
        let page = format!("{:?}{:?}{:?}{:?}", s.tab, (s.tab == Tab::Home).then_some(s.home), (s.tab == Tab::Accounts).then_some(&s.filter), (s.tab == Tab::Settings).then_some(s.set));
        if page != self.page { self.page.clone_from(&page); self.since = now; }
        let t = if calm { 1.0 } else { ease(((now - self.since) / 0.24) as f32) };
        if t < 1.0 { ui.ctx().request_repaint(); }
        let area = Rect::from_min_max(pos2(edge, body.top()), body.max);
        let mut c = ui.new_child(UiBuilder::new().max_rect(area).id_salt("main"));
        c.set_clip_rect(area);
        c.set_opacity(t);
        ScrollArea::vertical().id_salt(&page).auto_shrink(false).show(&mut c, |ui| {
            let side = ((area.width() - 900.0) / 2.0).max(20.0 + 24.0 * (1.0 - open));
            Frame::NONE.inner_margin(Margin { left: side as i8 as f32 as i8, right: side.min(120.0) as i8, top: 0, bottom: 0 }).show(ui, |ui| {
                space(ui, 8.0 + (1.0 - t) * 6.0);
                pages::main(ui, s, &mut out);
                space(ui, if s.launch.is_some() { 110.0 } else { 28.0 });
            });
        });
        if open < 1.0 {
            let mut c = ui.new_child(UiBuilder::new().max_rect(area).id_salt("open side"));
            c.set_opacity(1.0 - open);
            if icon_button(&mut c, s, pos2(body.left() + 24.0, body.top() + 23.0), ic::CHEVRON_RIGHT, "Show sidebar").clicked() { out.acts.push(Act::Side(true)); }
        }
        overlay::show(ui, s, &mut self.ghosts, area, &mut out);
        resize(ui, full);

        if let Some(m) = out.menu { self.s.menu = Some(m); }
        if !out.acts.is_empty() { ui.ctx().request_repaint(); }
        for a in out.acts { self.s.act(a); }
    }

    fn top(&mut self, ui: &mut Ui, r: Rect, out: &mut Out) {
        let drag = ui.interact(r, Id::unique("title bar"), Sense::click_and_drag());
        let big = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.drag_started_by(PointerButton::Primary) { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
        if drag.double_clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!big)); }
        let y = r.top() + 28.0;
        let left = r.left() + if MAC { 66.0 } else { 0.0 }; // the three buttons of macOS are there
        logo(ui.painter(), pos2(left + 30.0, y), 26.0);
        label(ui.painter(), pos2(left + 51.0, y), L, crate::NAME, 14.5, W::Semi, TEXT, 220.0);

        let tabs = [(Tab::Home, ic::HOUSE, "Home"), (Tab::Accounts, ic::USERS, "Accounts"), (Tab::Games, ic::GAMEPAD_2, "Games"), (Tab::Friends, ic::HEART, "Friends"), (Tab::Settings, ic::SETTINGS, "Settings")];
        let left = r.center().x - tabs.len() as f32 * 20.0;
        for (n, (tab, i, name)) in tabs.into_iter().enumerate() {
            let c = pos2(left + 20.0 + n as f32 * 40.0, y - 1.0);
            let on = self.s.tab == tab;
            let h = hit(ui, &self.s, Rect::from_center_size(c, vec2(36.0, 32.0)), ("tab", n), name, None);
            let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, 0.16);
            icon(ui.painter(), c, i, 17.0, mix(MUTED, TEXT, t.max(h.hot)));
            tip(ui, &h.r, name);
            if h.clicked() { out.acts.push(Act::Tab(tab)); }
            if on {
                let goal = c.x - r.left();
                let m = self.mark.get_or_insert(Spring { x: goal, v: 0.0 });
                if self.s.settings.calm { *m = Spring { x: goal, v: 0.0 }; } else if m.to(goal, ui.input(|i| i.stable_dt).min(0.033)) { ui.ctx().request_repaint(); }
            }
        }
        if let Some(m) = self.mark {
            // stretches a little while it moves
            let w = 26.0 + (m.v.abs() * 0.012).min(14.0);
            ui.painter().rect_filled(Rect::from_center_size(pos2(r.left() + m.x, y + 16.0), vec2(w, 2.0)), 1.0, TEXT);
        }
        if MAC { return; }
        for (n, (i, name)) in [(ic::X, "Close"), (ic::SQUARE, "Maximize"), (ic::MINUS, "Minimize")].into_iter().enumerate() {
            let b = Rect::from_min_size(pos2(r.right() - 44.0 * (n + 1) as f32, r.top()), vec2(44.0, 36.0));
            let h = hit(ui, &self.s, b, ("window", n), name, None);
            let (bg, fg) = if n == 0 { (Color32::from_rgb(196, 43, 28), TEXT) } else { (Color32::from_rgb(34, 34, 34), TEXT) };
            ui.painter().rect_filled(b, 0.0, bg.gamma_multiply(h.hot));
            icon(ui.painter(), b.center(), i, if n == 1 { 11.5 } else { 15.0 }, mix(Color32::from_rgb(175, 175, 175), fg, h.hot));
            if h.clicked() { ui.ctx().send_viewport_cmd(match n { 0 => ViewportCommand::Close, 1 => ViewportCommand::Maximized(!big), _ => ViewportCommand::Minimized(true) }); }
        }
    }

    fn keys(&mut self, ui: &Ui) {
        if self.s.dialog.is_some() { return; }
        let typing = ui.ctx().egui_wants_keyboard_input();
        let mut a = vec![];
        ui.input_mut(|i| {
            for (k, t) in [(Key::Num1, Tab::Home), (Key::Num2, Tab::Accounts), (Key::Num3, Tab::Games), (Key::Num4, Tab::Friends), (Key::Num5, Tab::Settings), (Key::Comma, Tab::Settings)] { if i.consume_key(Modifiers::COMMAND, k) { a.push(Act::Tab(t)); } }
            if !typing && i.consume_key(Modifiers::COMMAND, Key::A) { a.push(Act::Only(self.s.ready())); }
        });
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            if !matches!(self.s.tab, Tab::Games | Tab::Accounts | Tab::Friends) { a.push(Act::Tab(Tab::Games)); }
            ui.memory_mut(|m| m.request_focus(Id::unique("find")));
        }
        for a in a { self.s.act(a); }
    }
}

/// A frameless window has no edges to grab, so the outer 5 pixels take that job.
fn resize(ui: &mut Ui, r: Rect) {
    if MAC || ui.input(|i| i.viewport().maximized.unwrap_or(false)) { return; }
    let Some(p) = ui.input(|i| i.pointer.latest_pos()) else { return };
    let (w, e, n, s) = (p.x < r.left() + 5.0, p.x > r.right() - 5.0, p.y < r.top() + 5.0, p.y > r.bottom() - 5.0);
    let (d, c) = match (n, s, w, e) {
        (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe), (true, _, _, true) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (_, true, true, _) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw), (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (ResizeDirection::North, CursorIcon::ResizeVertical), (_, true, ..) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        (_, _, true, _) => (ResizeDirection::West, CursorIcon::ResizeHorizontal), (_, _, _, true) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        _ => return,
    };
    ui.ctx().set_cursor_icon(c);
    if ui.input(|i| i.pointer.primary_pressed()) { ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d)); }
}
