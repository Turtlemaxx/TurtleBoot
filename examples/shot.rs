//! Opens the real window off-screen, saves one picture and quits: cargo run --example shot -- out.png
use tb::{app::App, demo::{self, Demo}, theme};
use eframe::egui;

struct Shot(App, u32, std::time::Instant);
impl eframe::App for Shot {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.0.show(ui);
        self.1 += 1;
        if self.1 == 90 {
            println!("90 frames in {:?}", self.2.elapsed());
            let ctx = ui.ctx().clone();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |i| {
                image::save_buffer(std::env::args().nth(1).unwrap(), i.as_raw(), i.resolution()[0] as u32, i.resolution()[1] as u32, image::ColorType::Rgba8).unwrap();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            })));
        }
        ui.ctx().request_repaint();
    }
}
fn main() -> eframe::Result {
    let viewport = egui::ViewportBuilder::default().with_decorations(false).with_active(false).with_taskbar(false).with_position([-4000.0, 100.0]).with_inner_size([1040.0, 640.0]);
    eframe::run_native("shot", eframe::NativeOptions { viewport, ..Default::default() }, Box::new(|cc| { theme::install(&cc.egui_ctx); Ok(Box::new(Shot(App::new(demo::state(Demo::Normal)), 0, std::time::Instant::now()))) }))
}
