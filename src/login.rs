//! The sign-in window: the real Roblox page, in its own process and without any saved data.
//! It hands the finished sign-in to the app through a pipe and closes.
use std::{io::Write, time::{Duration, Instant}};
use tao::{dpi::LogicalSize, event::{Event, StartCause, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder};
use wry::{WebContext, WebViewBuilder};

const COOKIE: &str = ".ROBLOSECURITY";
fn host(url: &str) -> &str { url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or_default() }

/// `page` is always the Roblox sign-in, except in tests.
pub fn run(page: &str) -> ! {
    let say = |s: &str| { let mut o = std::io::stdout(); _ = writeln!(o, "{s}"); _ = o.flush(); };
    let events = EventLoopBuilder::<String>::with_user_event().build();
    let title = |h: &str| format!("Sign in · {h}");
    let look = WindowBuilder::new();
    #[cfg(debug_assertions)]
    let look = if std::env::var_os("TB_TEST_AWAY").is_some() { look.with_position(tao::dpi::LogicalPosition::new(-4000.0, 100.0)).with_focused(false) } else { look };
    let Ok(window) = look.with_title(title(host(page))).with_inner_size(LogicalSize::new(480.0, 720.0)).with_background_color((14, 14, 14, 255)).build(&events) else { say("!"); std::process::exit(1) };
    let mut data = WebContext::new(Some(crate::store::folder().join("browser")));
    let proxy = events.create_proxy();
    // the title shows whose page this is, like an address bar
    let view = WebViewBuilder::new_with_web_context(&mut data).with_url(page).with_incognito(true).with_background_color((14, 14, 14, 255))
        .with_on_page_load_handler(move |_, url| _ = proxy.send_event(url)).build(&window);
    let Ok(view) = view else { say("!"); std::process::exit(1) };
    let origin = format!("{}://{}", page.split("://").next().unwrap_or("https"), host(page));
    events.run(move |e, _, flow| {
        match e {
            Event::NewEvents(StartCause::Init) => *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(700)),
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(700));
                let found = view.cookies_for_url(&origin).ok().and_then(|l| l.into_iter().find(|c| c.name() == COOKIE && c.value().len() > 20));
                if let Some(c) = found { window.set_visible(false); say(c.value()); std::process::exit(0); }
            }
            Event::UserEvent(url) => window.set_title(&title(host(&url))),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => std::process::exit(0),
            _ => {}
        }
    })
}
