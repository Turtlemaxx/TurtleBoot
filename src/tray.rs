//! Icon next to the clock. The window hides instead of closing while it is on.
use crate::win;
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent, menu::{Menu, MenuEvent, MenuItem}};

pub struct Tray(TrayIcon);
impl Tray {
    /// `wake` runs after the window is back, `quit` before the app ends.
    pub fn new(title: &str, window: isize, on: bool, wake: impl Fn() + Send + Sync + Clone + 'static, quit: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let img = image::load_from_memory(include_bytes!("../assets/tray.png")).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        let menu = Menu::new();
        menu.append_items(&[&MenuItem::with_id("open", "Open", true, None), &MenuItem::with_id("quit", "Quit", true, None)]).ok()?;
        let t = TrayIconBuilder::new().with_tooltip(title).with_icon(Icon::from_rgba(img.into_raw(), w, h).ok()?).with_menu(Box::new(menu)).with_menu_on_left_click(false).build().ok()?;
        _ = t.set_visible(on);
        let open = move || { win::show(window); wake(); };
        let again = open.clone();
        TrayIconEvent::set_event_handler(Some(move |e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { open(); }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| if e.id == "quit" { quit(); std::process::exit(0) } else { again(); })));
        Some(Self(t))
    }
    pub fn set(&self, on: bool) { _ = self.0.set_visible(on); }
}
