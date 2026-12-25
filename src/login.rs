//! The sign-in window: the real Roblox page, in its own process and without any saved data.
//! It hands the finished sign-in to the app through a pipe and closes.
use std::{io::Write, time::{Duration, Instant}};
use tao::{dpi::LogicalSize, event::{Event, StartCause, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, window::WindowBuilder};
use wry::{NewWindowResponse, WebContext, WebViewBuilder, cookie::Cookie};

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
    let home = host(page).to_owned();
    events.run(move |e, _, flow| {
        match e {
            Event::NewEvents(StartCause::Init) => *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(700)),
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(700));
                let found = view.cookies().ok().and_then(|l| l.into_iter().find(|c| is_sign_in(c, &home)));
                if let Some(c) = found { window.set_visible(false); say(c.value()); std::process::exit(0); }
            }
            Event::UserEvent(url) => window.set_title(&title(host(&url))),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => std::process::exit(0),
            _ => {}
        }
    })
}

/// The sign-in as a browser cookie for every part of roblox.com.
pub fn sign_in(page: &str, value: &str) -> Cookie<'static> {
    let safe = page.starts_with("https://");
    // two dots, because the cookie library cuts one off. Without any the cookie would not count for www.roblox.com.
    let domain = if safe { "..roblox.com".into() } else { host(page).split(':').next().unwrap_or_default().to_owned() };
    let c = Cookie::build((COOKIE, value.to_owned())).domain(domain).path("/").http_only(true);
    if safe { c.secure(true).build() } else { c.build() } // macOS takes even "not secure" as secure
}
/// The library can also ask for the cookies of one address, but on a Mac it then misses those of roblox.com for www.roblox.com.
pub fn is_sign_in(c: &Cookie, host: &str) -> bool {
    let host = host.split(':').next().unwrap_or_default();
    c.name() == COOKIE && c.value().len() > 20 && c.domain().is_some_and(|d| host == d || host.strip_suffix(d).is_some_and(|r| r.ends_with('.')))
}

enum Msg { Page(String), Go(String), Show, End }
fn roblox(host: &str) -> bool { host == "roblox.com" || host.ends_with(".roblox.com") }

/// The website as one account, in its own process. The app sends the sign-in and the name through a pipe, never as an argument.
/// Nothing stays on disk. Roblox may renew the sign-in while somebody browses, so a new one goes back to the app.
/// The window closes when the app ends the pipe.
pub fn browse(page: &str, id: u64) -> ! {
    // not `lines()` here: that would keep the pipe locked for the thread below
    let next = || { let mut l = String::new(); _ = std::io::stdin().read_line(&mut l); l.trim().to_owned() };
    let (mut now, name) = (next(), next());
    if now.is_empty() { std::process::exit(1); }
    let say = |s: &str| { let mut o = std::io::stdout(); _ = writeln!(o, "{s}"); _ = o.flush(); };
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let title = move |h: &str| format!("{name} · {h}");
    let look = WindowBuilder::new();
    #[cfg(debug_assertions)]
    let look = if std::env::var_os("TB_TEST_AWAY").is_some() { look.with_position(tao::dpi::LogicalPosition::new(-4000.0, 100.0)).with_focused(false) } else { look };
    let icon = image::load_from_memory(include_bytes!("../assets/tray.png")).ok().and_then(|i| { let i = i.to_rgba8(); let (w, h) = i.dimensions(); tao::window::Icon::from_rgba(i.into_raw(), w, h).ok() });
    let Ok(window) = look.with_title(title(host(page))).with_window_icon(icon).with_theme(Some(tao::window::Theme::Dark)).with_inner_size(LogicalSize::new(1060.0, 740.0)).with_background_color((14, 14, 14, 255)).build(&events) else { say("!"); std::process::exit(1) };
    // every account gets its own folder, otherwise two windows would share one sign-in
    let mut data = WebContext::new(Some(crate::store::folder().join(format!("web-{id}"))));
    let (loaded, wanted, pipe) = (events.create_proxy(), events.create_proxy(), events.create_proxy());
    let view = WebViewBuilder::new_with_web_context(&mut data).with_incognito(true).with_background_color((14, 14, 14, 255))
        .with_on_page_load_handler(move |_, url| _ = loaded.send_event(Msg::Page(url)))
        .with_new_window_req_handler(move |url, _| {
            if roblox(host(&url)) { _ = wanted.send_event(Msg::Go(url)); } else if url.starts_with("https://") { crate::win::browse(&url); }
            NewWindowResponse::Deny
        }).build(&window);
    let Ok(view) = view else { say("!"); std::process::exit(1) };
    let home = host(page).to_owned();
    if view.set_cookie(&sign_in(page, &now)).is_err() || view.load_url(page).is_err() { say("!"); std::process::exit(1); }
    std::thread::spawn(move || {
        for l in std::io::stdin().lines().map_while(Result::ok) { if l == "show" { _ = pipe.send_event(Msg::Show); } }
        _ = pipe.send_event(Msg::End);
    });
    let pause = Duration::from_millis(1500);
    let mut view = Some(view);
    events.run(move |e, _, flow| {
        let mut look = || if let Some(c) = view.iter().flat_map(|v| v.cookies()).flatten().find(|c| is_sign_in(c, &home)) && c.value() != now { now = c.value().to_owned(); say(&now); };
        match e {
            Event::NewEvents(StartCause::Init) => *flow = ControlFlow::WaitUntil(Instant::now() + pause),
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => { *flow = ControlFlow::WaitUntil(Instant::now() + pause); look(); }
            Event::UserEvent(Msg::Page(url)) => window.set_title(&title(host(&url))),
            Event::UserEvent(Msg::Go(url)) => _ = view.as_ref().map(|v| v.load_url(&url)),
            Event::UserEvent(Msg::Show) => { window.set_minimized(false); window.set_focus(); }
            Event::UserEvent(Msg::End) | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => { look(); window.set_visible(false); drop(view.take()); std::process::exit(0); } // closed properly, the browser lets go of its folder sooner
            _ => {}
        }
    })
}
