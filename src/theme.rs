//! Colors, fonts and the few numbers everything shares.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const fn g(v: u8) -> Color32 { Color32::from_rgb(v, v, v) }

pub const BG: Color32 = g(14);
pub const CARD: Color32 = g(18);
pub const HOVER: Color32 = g(23);
pub const ACTIVE: Color32 = g(27);
pub const FLOAT: Color32 = g(22);
pub const BTN: Color32 = g(33);
pub const BTN_HOVER: Color32 = g(43);
pub const LINE: Color32 = g(26);
pub const EDGE: Color32 = g(36);
pub const TEXT: Color32 = g(245);
pub const TEXT2: Color32 = g(205);
pub const MUTED: Color32 = g(138);
pub const ACCENT: Color32 = Color32::from_rgb(167, 139, 250);
pub const WARN: Color32 = Color32::from_rgb(222, 178, 104);
pub const RED: Color32 = Color32::from_rgb(242, 116, 116);

pub const TOP: f32 = 56.0;
pub const SIDE: f32 = 224.0;
pub const RADIUS: f32 = 10.0;

#[derive(Clone, Copy, PartialEq)]
pub enum W { Regular, Medium, Semi }

pub fn font(size: f32, w: W) -> FontId {
    FontId::new(size, match w { W::Regular => FontFamily::Proportional, W::Medium => FontFamily::Name("medium".into()), W::Semi => FontFamily::Name("semi".into()) })
}
pub fn icons(size: f32) -> FontId { FontId::new(size, FontFamily::Name("icons".into())) }

pub fn install(ctx: &egui::Context) {
    let mut f = FontDefinitions::empty();
    for (name, data) in [
        ("regular", &include_bytes!("../assets/fonts/Geist-Regular.ttf")[..]),
        ("medium", &include_bytes!("../assets/fonts/Geist-Medium.ttf")[..]),
        ("semi", &include_bytes!("../assets/fonts/Geist-SemiBold.ttf")[..]),
        ("icons", &include_bytes!("../assets/fonts/icons.ttf")[..]),
    ] {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
        f.families.insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    f.families.insert(FontFamily::Proportional, vec!["regular".into()]);
    f.families.insert(FontFamily::Monospace, vec!["regular".into()]);
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::Vec2::ZERO;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.bar_width = 6.0;
        s.spacing.scroll.floating_width = 4.0;
        s.interaction.selectable_labels = false;
        s.visuals.override_text_color = None;
        s.visuals.panel_fill = BG;
        s.visuals.selection.bg_fill = Color32::from_rgb(72, 60, 112);
        s.visuals.text_cursor.stroke = egui::Stroke::new(1.5, TEXT);
        s.visuals.weak_text_color = Some(MUTED);
        for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active] {
            w.bg_fill = EDGE; w.fg_stroke.color = g(70);
        }
    });
}
