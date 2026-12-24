//! Drawing helpers. Every control is painted here, so the whole app shares one look.
use crate::{ic, pic::Pic, sound::Kind, state::State, theme::{self, *}};
use eframe::egui::*;
use std::{collections::HashMap, hash::Hash, sync::{Arc, LazyLock, Mutex}};

pub const L: Align2 = Align2::LEFT_CENTER;
pub const C: Align2 = Align2::CENTER_CENTER;
pub const R: Align2 = Align2::RIGHT_CENTER;

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 { a.lerp_to_gamma(b, t.clamp(0.0, 1.0)) }
pub fn ease(t: f32) -> f32 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4) }
/// Goes a little past the goal and settles.
pub fn spring(t: f32) -> f32 { let u = t.clamp(0.0, 1.0) - 1.0; 1.0 + 2.2 * u * u * u + 1.2 * u * u }

pub fn cut(p: &Painter, s: &str, size: f32, w: W, color: Color32, max: f32) -> Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(s.into(), font(size, w), color);
    job.wrap = text::TextWrapping::truncate_at_width(max.max(1.0));
    p.layout_job(job)
}
#[allow(clippy::too_many_arguments)]
pub fn label(p: &Painter, pos: Pos2, a: Align2, s: &str, size: f32, w: W, color: Color32, max: f32) -> Rect {
    let g = cut(p, s, size, w, color, max);
    let r = a.anchor_size(pos, g.size());
    p.galley(r.min, g, color);
    r
}
pub fn width(p: &Painter, s: &str, size: f32, w: W) -> f32 { cut(p, s, size, w, TEXT, f32::INFINITY).size().x }
pub fn icon(p: &Painter, c: Pos2, i: char, size: f32, color: Color32) { p.text(c, C, i, icons(size), color); }
/// Name with a quieter line below it.
pub fn two(p: &Painter, r: Rect, a: &str, b: &str, color: Color32) {
    label(p, pos2(r.left(), r.center().y - 9.0), L, a, 13.5, W::Semi, color, r.width());
    label(p, pos2(r.left(), r.center().y + 9.0), L, b, 12.0, W::Regular, MUTED, r.width());
}

// ---------- pictures ----------
type Cache = HashMap<(usize, u32), (TextureHandle, u64)>;
/// Scaled to the exact pixels on screen, so small pictures stay sharp. Only a few per frame, so scrolling stays smooth.
fn texture(ctx: &Context, pic: &Pic, px: u32) -> Option<TextureId> {
    let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<(Cache, u64, u32)>>>(Id::unique("pictures")).clone());
    let (cache, frame, made) = &mut *cache.lock().unwrap();
    let now = ctx.cumulative_frame_nr();
    if *frame != now { (*frame, *made) = (now, 0); if cache.len() > 300 { cache.retain(|_, (_, seen)| *seen + 600 > now); } }
    if let Some((t, seen)) = cache.get_mut(&(pic.key, px)) { *seen = now; return Some(t.id()); }
    *made += 1;
    if *made > 6 { ctx.request_repaint(); return None; }
    let img = image::imageops::resize(&*pic.img, px, px, image::imageops::FilterType::Lanczos3);
    let t = ctx.load_texture("picture", ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &img), TextureOptions::LINEAR);
    let id = t.id();
    cache.insert((pic.key, px), (t, now));
    Some(id)
}
const WHOLE: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };
fn drawn(p: &Painter, r: Rect, px: f32, pic: Option<&Pic>, radius: f32, tint: Color32, none: char) {
    match pic.and_then(|d| texture(p.ctx(), d, (px * p.pixels_per_point()).round() as u32)) {
        Some(id) => { p.add(epaint::RectShape::filled(r, radius, tint).with_texture(id, WHOLE)); }
        None if pic.is_none() => icon(p, r.center(), none, (r.width() * 0.42).clamp(12.0, 30.0), MUTED.gamma_multiply(tint.a() as f32 / 255.0)),
        None => {}
    }
}
pub fn picture(p: &Painter, r: Rect, pic: Option<&Pic>, radius: f32, tint: Color32) {
    p.rect_filled(r, radius, mix(BG, g(38), tint.a() as f32 / 255.0));
    drawn(p, r, r.width(), pic, radius, tint, ic::GAMEPAD_2);
}
/// Cover that may be drawn a little smaller than its texture.
pub fn picture_in(p: &Painter, r: Rect, full: f32, pic: Option<&Pic>, radius: f32) { drawn(p, r, full, pic, radius, Color32::WHITE, ic::GAMEPAD_2); }
const fn g(v: u8) -> Color32 { Color32::from_rgb(v, v, v) }
pub fn face(p: &Painter, c: Pos2, size: f32, pic: Option<&Pic>, strength: f32) {
    let r = Rect::from_center_size(c, Vec2::splat(size));
    p.rect_filled(r, size / 2.0, mix(BG, g(38), strength));
    drawn(p, r, size, pic, size / 2.0, Color32::WHITE.gamma_multiply(strength), ic::USER);
}
/// Small purple dot: this account is in a game.
pub fn dot(p: &Painter, c: Pos2, size: f32, behind: Color32) {
    let c = c + Vec2::splat(size * 0.36);
    p.circle_filled(c, 5.5, behind); p.circle_filled(c, 3.5, ACCENT);
}
pub fn logo(p: &Painter, c: Pos2, size: f32) {
    static LOGO: LazyLock<Option<Pic>> = LazyLock::new(|| Pic::read(include_bytes!("../assets/logo.png")));
    drawn(p, Rect::from_center_size(c, Vec2::splat(size)), size, LOGO.as_ref(), 0.0, Color32::WHITE, ic::GAMEPAD_2);
}
pub fn spinner(ui: &Ui, c: Pos2, r: f32, color: Color32) {
    let t = ui.input(|i| i.time) as f32 * 6.0;
    ui.painter().add(Shape::line((0..=24).map(|i| { let a = t + i as f32 / 24.0 * 4.4; c + vec2(a.cos(), a.sin()) * r }).collect(), Stroke::new(2.0, color)));
    ui.ctx().request_repaint();
}

// ---------- pressing things ----------
pub struct Hit { pub r: Response, pub hot: f32, pub down: bool }
impl Hit { pub fn clicked(&self) -> bool { self.r.clicked() } }

/// One pressable area: click sound on press, soft hover, focus ring, name for screen readers.
pub fn hit(ui: &mut Ui, s: &State, rect: Rect, id: impl Hash + std::fmt::Debug, name: &str, on: Option<bool>) -> Hit {
    let r = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    r.widget_info(|| match on { Some(v) => WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), v, name), None => WidgetInfo::labeled(Role::Button, ui.is_enabled(), name) });
    let down = r.is_pointer_button_down_on();
    let key = r.clicked() && r.has_focus();
    if key || (down && ui.input(|i| i.pointer.primary_pressed())) {
        s.sound(match on { Some(false) => Kind::On, Some(true) => Kind::Off, None => Kind::Click });
    }
    let time = if s.settings.calm { 0.0 } else { 0.13 };
    let hot = ui.ctx().animate_bool_with_time(r.id.with("hot"), r.contains_pointer() && ui.is_enabled(), time);
    if r.has_focus() { ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.5, ACCENT), StrokeKind::Outside); }
    Hit { r, hot, down }
}
/// The first tooltip waits, the next ones come at once.
pub fn tip(ui: &Ui, r: &Response, text: &str) {
    let (id, now) = (Id::unique("tip"), ui.input(|i| i.time));
    if !r.hovered() || r.is_pointer_button_down_on() { return; }
    let (mut who, mut since, mut seen, mut gone): (Id, f64, f64, bool) = ui.data(|d| d.get_temp(id)).unwrap_or((Id::NULL, 0.0, -9.0, false));
    if who != r.id { gone = false; since = if now - seen < 0.35 { now - 1.0 } else { now }; who = r.id; }
    if ui.input(|i| i.pointer.any_pressed()) { gone = true; }
    if now - since >= 0.5 && !gone {
        seen = now;
        let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, id));
        let g = cut(&p, text, 12.0, W::Medium, TEXT2, 260.0);
        let size = g.size() + vec2(16.0, 10.0);
        let screen = ui.ctx().content_rect().shrink(6.0);
        let y = if r.rect.bottom() + 6.0 + size.y < screen.bottom() { r.rect.bottom() + 6.0 } else { r.rect.top() - 6.0 - size.y };
        let b = Rect::from_min_size(pos2((r.rect.center().x - size.x / 2.0).clamp(screen.left(), (screen.right() - size.x).max(screen.left())), y), size);
        p.rect(b, 7.0, FLOAT, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        p.galley(b.min + vec2(8.0, 5.0), g, TEXT2);
        ui.ctx().request_repaint_after_secs(0.3);
    } else { ui.ctx().request_repaint_after_secs((0.5 - (now - since)).max(0.02) as f32); }
    ui.data_mut(|d| d.insert_temp(id, (who, since, seen, gone)));
}

#[derive(Clone, Copy, PartialEq)]
pub enum K { Main, Soft, Danger }
pub fn button_width(p: &Painter, i: Option<char>, text: &str) -> f32 { width(p, text, 13.0, W::Medium) + if i.is_some() { 48.0 } else { 28.0 } }
pub fn button(ui: &mut Ui, s: &State, r: Rect, i: Option<char>, text: &str, k: K, on: bool) -> bool {
    let h = ui.add_enabled_ui(on, |ui| hit(ui, s, r, ("btn", text), text, None)).inner;
    let (bg, fg) = match k {
        K::Main => (mix(g(236), Color32::WHITE, h.hot), BG),
        K::Soft => (mix(BTN, BTN_HOVER, h.hot), TEXT),
        K::Danger => (mix(Color32::from_rgb(48, 27, 27), Color32::from_rgb(64, 33, 33), h.hot), RED),
    };
    let dim = if on { 1.0 } else { 0.4 };
    let press = ui.ctx().animate_bool_with_time(h.r.id.with("down"), h.down && on, 0.07);
    let p = ui.painter();
    p.rect_filled(r.shrink(press * 1.2), 8.0, bg.gamma_multiply(dim));
    let fg = fg.gamma_multiply(dim);
    let w = button_width(p, i, text) - 28.0;
    let x = r.center().x - w / 2.0;
    if let Some(i) = i { icon(p, pos2(x + 7.0, r.center().y), i, 14.0, fg); }
    label(p, pos2(x + if i.is_some() { 20.0 } else { 0.0 }, r.center().y), L, text, 13.0, W::Medium, fg, 400.0);
    h.clicked()
}
/// Button that ends at `right`. Returns the click and the x where it starts.
#[allow(clippy::too_many_arguments)]
pub fn button_at(ui: &mut Ui, s: &State, right: Pos2, i: Option<char>, text: &str, k: K, on: bool) -> (bool, f32) {
    let w = button_width(ui.painter(), i, text).round();
    let r = Rect::from_min_size(pos2(right.x - w, right.y - 16.0), vec2(w, 32.0));
    (button(ui, s, r, i, text, k, on), r.left())
}
pub fn icon_button(ui: &mut Ui, s: &State, c: Pos2, i: char, name: &str) -> Response {
    let r = Rect::from_center_size(c, Vec2::splat(30.0));
    let h = hit(ui, s, r, ("icon", name), name, None);
    ui.painter().rect_filled(r, 8.0, Color32::WHITE.gamma_multiply(h.hot * 0.07));
    icon(ui.painter(), c, i, 16.0, mix(MUTED, TEXT, h.hot));
    tip(ui, &h.r, name.split(" · ").next().unwrap_or(name));
    h.r
}
/// Quiet text that lights up, like "All games ↗". `right` is where it ends.
pub fn link(ui: &mut Ui, s: &State, right: Pos2, text: &str, arrow: bool, color: Color32) -> (bool, f32) {
    let w = width(ui.painter(), text, 12.5, W::Medium) + if arrow { 15.0 } else { 0.0 };
    let r = Rect::from_min_size(pos2(right.x - w, right.y - 12.0), vec2(w, 24.0));
    let h = hit(ui, s, r.expand2(vec2(6.0, 2.0)), ("link", text), text, None);
    let c = mix(color, if color == MUTED { TEXT } else { mix(color, TEXT, 0.35) }, h.hot);
    label(ui.painter(), r.left_center(), L, text, 12.5, W::Medium, c, 400.0);
    if arrow { icon(ui.painter(), pos2(r.right() - 3.5 + h.hot, r.center().y - h.hot), ic::ARROW_UP_RIGHT, 13.0, c); }
    (h.clicked(), r.left())
}
pub fn switch(ui: &mut Ui, s: &State, right: Pos2, on: bool, name: &str) -> bool {
    let r = Rect::from_min_size(pos2(right.x - 36.0, right.y - 10.0), vec2(36.0, 20.0));
    let h = hit(ui, s, r, ("switch", name), name, Some(on));
    let t = ui.ctx().animate_bool_with_time(h.r.id.with("on"), on, if s.settings.calm { 0.0 } else { 0.26 });
    let k = if on { spring(t) } else { 1.0 - spring(1.0 - t) };
    let p = ui.painter();
    p.rect_filled(r, 10.0, mix(mix(g(44), g(54), h.hot), ACCENT, t));
    p.circle_filled(pos2(r.left() + 10.0 + 16.0 * k, r.center().y), 7.0, mix(g(170), g(20), t));
    h.clicked()
}
pub fn choice<T: Copy + PartialEq>(ui: &mut Ui, s: &State, right: Pos2, now: T, all: &[(T, &str)]) -> Option<T> {
    let w: Vec<f32> = all.iter().map(|(_, t)| (width(ui.painter(), t, 12.5, W::Medium) + 24.0).round()).collect();
    let r = Rect::from_min_size(pos2(right.x - w.iter().sum::<f32>() - 4.0, right.y - 16.0), vec2(w.iter().sum::<f32>() + 4.0, 32.0));
    ui.painter().rect(r, 8.0, BG, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let at = all.iter().position(|(v, _)| *v == now).unwrap_or(0);
    let time = if s.settings.calm { 0.0 } else { 0.16 };
    let id = ui.scope_id().with(all[0].1);
    let x = ui.ctx().animate_value_with_time(id, w[..at].iter().sum(), time);
    let ww = ui.ctx().animate_value_with_time(id.with("w"), w[at], time);
    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 2.0 + x, r.top() + 2.0), vec2(ww, 28.0)), 6.0, BTN);
    let (mut left, mut out) = (r.left() + 2.0, None);
    for ((v, t), w) in all.iter().zip(w) {
        let b = Rect::from_min_size(pos2(left, r.top() + 2.0), vec2(w, 28.0));
        let h = hit(ui, s, b, ("choice", t), t, None);
        label(ui.painter(), b.center(), C, t, 12.5, W::Medium, if *v == now { TEXT } else { mix(MUTED, TEXT, h.hot) }, w);
        if h.clicked() && *v != now { out = Some(*v); }
        left += w;
    }
    out
}
/// Returns true when the handle was let go.
pub fn slider(ui: &mut Ui, right: Pos2, v: &mut u32, min: u32, max: u32, step: u32, unit: &str, name: &str) -> bool {
    label(ui.painter(), right, R, &format!("{v}{unit}"), 13.0, W::Medium, TEXT, 60.0);
    let r = Rect::from_min_size(pos2(right.x - 212.0, right.y - 12.0), vec2(160.0, 24.0));
    let h = ui.interact(r, ui.scope_id().with(name), Sense::click_and_drag());
    let n = *v;
    h.widget_info(|| WidgetInfo { value: Some(n as f64), ..WidgetInfo::labeled(Role::Slider, true, name) });
    if let Some(p) = h.interact_pointer_pos() {
        let t = ((p.x - r.left() - 7.0) / (r.width() - 14.0)).clamp(0.0, 1.0);
        *v = min + ((t * (max - min) as f32 / step as f32).round() as u32) * step;
    }
    if h.has_focus() {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight)) { *v = (*v + step).min(max); }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft)) { *v = v.saturating_sub(step).max(min); }
        ui.painter().rect_stroke(r, 8.0, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
    }
    let t = ui.ctx().animate_value_with_time(h.id.with("x"), (*v - min) as f32 / (max - min) as f32, 0.08);
    let hot = ui.ctx().animate_bool_with_time(h.id.with("hot"), h.hovered() || h.dragged(), 0.13);
    let (y, x) = (r.center().y, r.left() + 7.0 + t * (r.width() - 14.0));
    let p = ui.painter();
    p.rect_filled(Rect::from_min_max(pos2(r.left(), y - 2.0), pos2(r.right(), y + 2.0)), 2.0, BTN_HOVER);
    p.rect_filled(Rect::from_min_max(pos2(r.left(), y - 2.0), pos2(x, y + 2.0)), 2.0, ACCENT);
    p.circle_filled(pos2(x, y), 6.5 + hot, TEXT);
    h.drag_stopped() || h.clicked()
}
/// Text field with an optional icon in front. An id that starts with "secret" shows dots. The id is fixed, so shortcuts can focus it.
pub fn field(ui: &mut Ui, r: Rect, i: Option<char>, text: &mut String, hint: &str, id: &str) -> Response {
    let hidden = id.starts_with("secret");
    let id = Id::unique(id);
    let focus = ui.ctx().animate_bool_with_time(id.with("focus"), ui.memory(|m| m.has_focus(id)), 0.13);
    ui.painter().rect(r, 9.0, CARD, Stroke::new(1.0, mix(g(32), g(92), focus)), StrokeKind::Inside);
    if let Some(i) = i { icon(ui.painter(), pos2(r.left() + 20.0, r.center().y), i, 15.0, MUTED); }
    let inner = Rect::from_min_max(pos2(r.left() + if i.is_some() { 38.0 } else { 14.0 }, r.top()), pos2(r.right() - 12.0, r.bottom()));
    let mut c = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::left_to_right(Align::Center)));
    let out = c.add(TextEdit::singleline(text).id(id).password(hidden).frame(Frame::NONE).margin(Margin::ZERO).font(theme::font(13.5, W::Regular)).text_color(TEXT)
        .hint_text(RichText::new(hint).font(theme::font(13.5, W::Regular)).color(MUTED)).desired_width(inner.width()));
    out
}

// ---------- page parts, placed one below the other ----------
pub fn space(ui: &mut Ui, h: f32) { ui.allocate_space(vec2(ui.available_width(), h)); }
pub fn line(ui: &mut Ui, h: f32) -> Rect { ui.allocate_space(vec2(ui.available_width(), h)).1 }
pub fn title(ui: &mut Ui, s: &str) -> Rect {
    let r = line(ui, 28.0);
    label(ui.painter(), r.left_center(), L, s, 18.0, W::Semi, TEXT, r.width() - 160.0);
    space(ui, 14.0);
    r
}
/// Small heading. The returned area is free for links on the right.
pub fn section(ui: &mut Ui, s: &str) -> Rect {
    let r = line(ui, 24.0);
    label(ui.painter(), r.left_center(), L, s, 12.5, W::Medium, TEXT2, r.width());
    space(ui, 6.0);
    r
}
/// Flat card with one area per row.
pub fn card(ui: &mut Ui, rows: &[f32]) -> Vec<Rect> {
    let r = line(ui, rows.iter().sum());
    let p = ui.painter();
    p.rect_filled(r, RADIUS, CARD);
    let mut y = r.top();
    rows.iter().enumerate().map(|(i, h)| {
        if i > 0 { p.hline(r.x_range().shrink(14.0), y, Stroke::new(1.0, LINE)); }
        y += h;
        Rect::from_min_max(pos2(r.left(), y - h), pos2(r.right(), y))
    }).collect()
}
pub fn fact(ui: &Ui, r: Rect, name: &str, value: &str, color: Color32) {
    label(ui.painter(), pos2(r.left() + 16.0, r.center().y), L, name, 13.5, W::Regular, MUTED, r.width() * 0.6);
    label(ui.painter(), pos2(r.right() - 16.0, r.center().y), R, value, 13.5, W::Medium, color, r.width() * 0.4);
}
