#![windows_subsystem = "windows"]
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tb::{NAME, app::App, engine::Backend, launch::Names, login, sound, state::State, store, theme, tray::Tray, win};

fn main() -> eframe::Result {
    let has = |a: &str| std::env::args().any(|x| x == a);
    if has("--sign-in") {
        #[cfg(debug_assertions)]
        if let Ok(p) = std::env::var("TB_TEST_PAGE") { login::run(&p); }
        login::run("https://www.roblox.com/login");
    }
    let dir = store::folder();
    // one app per data folder, so two copies never write the same files
    let tag: String = dir.to_string_lossy().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    if !win::only_one(&format!("Local\\TurtleBoot{tag}"), NAME) { return Ok(()); }
    let hidden = has("--tray");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(NAME).with_decorations(false).with_inner_size([1040.0, 640.0]).with_min_inner_size([860.0, 540.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/tray.png")).unwrap_or_default()),
        centered: true,
        ..Default::default()
    };
    #[cfg(debug_assertions)]
    let options = if std::env::var_os("TB_TEST_AWAY").is_some() { eframe::NativeOptions { viewport: options.viewport.with_position([-4000.0, 100.0]).with_active(false).with_taskbar(false), centered: false, ..options } } else { options };
    eframe::run_native(NAME, options, Box::new(move |cc| {
        theme::install(&cc.egui_ctx);
        let window = handle(cc);
        round_corners(window);
        sound::start();
        let ctx = cc.egui_ctx.clone();
        let saved = Backend::load(&dir);
        let (mut back, say) = Backend::new(&dir, Names::real(), None, { let c = ctx.clone(); move || c.request_repaint() });
        back.window_of_app = window;
        let s = State::open(back, saved, say);
        let tray = Tray::new(NAME, window, s.settings.tray, move || ctx.request_repaint(), || {});
        Ok(Box::new(Window { on: s.settings.tray, app: App::new(s), tray, window, hide: hidden, frames: 0 }))
    }))
}

struct Window { app: App, tray: Option<Tray>, on: bool, window: isize, /// Started with Windows: stay next to the clock at first.
    hide: bool, frames: u32 }
impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.app.show(ui);
        self.frames += 1;
        let tray = self.app.s.settings.tray;
        if let Some(t) = &self.tray && tray != self.on { t.set(tray); self.on = tray; }
        if self.hide && self.frames == 2 { self.hide = false; if tray && self.tray.is_some() { win::hide(self.window); } }
        if self.hide { ui.ctx().request_repaint(); }
        if ui.input(|i| i.viewport().close_requested()) {
            self.app.s.save();
            if tray && self.tray.is_some() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose); win::hide(self.window); }
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { self.app.s.save(); }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { theme::BG.to_normalized_gamma_f32() }
}

fn handle(cc: &eframe::CreationContext) -> isize { match cc.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(), _ => 0 } }
/// Windows 11 rounds the frameless window and adds its shadow when asked to.
fn round_corners(window: isize) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute};
    let (round, border) = (2u32, 0x0026_2626u32); // DWMWCP_ROUND, 0x00BBGGRR
    for (key, value) in [(DWMWA_WINDOW_CORNER_PREFERENCE, &round), (DWMWA_BORDER_COLOR, &border)] {
        // SAFETY: the window is alive during creation and both attributes take one u32.
        unsafe { DwmSetWindowAttribute(window as _, key as _, std::ptr::from_ref(value).cast(), 4) };
    }
}
