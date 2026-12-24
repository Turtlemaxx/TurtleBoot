#![windows_subsystem = "windows"]
use eframe::egui;
use tb::{MAC, NAME, app::App, engine::Backend, export::END, launch::Names, login, sound, state::{Act, Dialog, Pick, State}, store, theme, tray::Tray, win};

fn main() -> eframe::Result {
    let has = |a: &str| std::env::args().any(|x| x == a);
    if has("--sign-in") {
        #[cfg(debug_assertions)]
        if let Ok(p) = std::env::var("TB_TEST_PAGE") { login::run(&p); }
        login::run("https://www.roblox.com/login");
    }
    if has("--website") {
        let id = std::env::args().filter_map(|a| a.parse().ok()).next().unwrap_or(0);
        #[cfg(debug_assertions)]
        if let Ok(p) = std::env::var("TB_TEST_PAGE") { login::browse(&p, id); }
        login::browse("https://www.roblox.com/home", id);
    }
    let dir = store::folder();
    // one app per data folder, so two copies never write the same files
    let tag: String = dir.to_string_lossy().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    if !win::only_one(&format!("Local\\TurtleBoot{tag}"), NAME) { return Ok(()); }
    let hidden = has("--tray");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(NAME).with_inner_size([1040.0, 640.0]).with_min_inner_size([860.0, 540.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/tray.png")).unwrap_or_default()),
        centered: true,
        ..Default::default()
    };
    // on a Mac the system draws its three buttons over our title bar and rounds the corners
    let v = options.viewport;
    let options = eframe::NativeOptions { viewport: if MAC { v.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false) } else { v.with_decorations(false) }, ..options };
    #[cfg(debug_assertions)]
    let options = if std::env::var_os("TB_TEST_AWAY").is_some() { eframe::NativeOptions { viewport: options.viewport.with_position([-4000.0, 100.0]).with_active(false).with_taskbar(false), centered: false, ..options } } else { options };
    eframe::run_native(NAME, options, Box::new(move |cc| {
        theme::install(&cc.egui_ctx);
        let window = win::own_window(cc);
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
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.show(ui);
        if let Some(p) = self.app.s.pick.take() {
            let w = rfd::FileDialog::new().set_parent(frame).add_filter("TurtleBoot export", &[END]);
            match p {
                Pick::Save(ids) => if let Some(f) = w.set_title("Export accounts").set_file_name(format!("TurtleBoot accounts.{END}")).save_file() { self.app.s.act(Act::Export(ids, f)); },
                Pick::Open => if let Some(file) = w.set_title("Import accounts").pick_file() { self.app.s.act(Act::Ask(Dialog::Import { file, password: String::new(), wrong: String::new(), busy: false })); },
            }
            ui.ctx().request_repaint();
        }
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
