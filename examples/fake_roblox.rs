//! Stand-in for Roblox in tests: same one-window lock, tray process, log file and window (off-screen).
//! It uses its own lock names, so it never meets a real Roblox.
use std::{io::Write, time::Duration};

fn main() {
    let link = std::env::args().find(|a| a.starts_with("roblox-player:") || a == "--launch-to-tray").unwrap_or_default();
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(60)); std::process::exit(9) }); // never left behind
    system::lock(&link);
    let part = |k: &str| link.split_once(k).map(|(_, r)| r.split(['+', '&', '%']).next().unwrap_or_default().to_owned()).unwrap_or_default();
    let user = part("gameinfo:ticket-");
    let place = part("placeId%3D");
    let server = match part("gameId%3D") { s if s.is_empty() => format!("{:08x}-0000-4000-8000-000000000000", std::process::id()), s => s };
    std::thread::spawn(move || { log(&server, &place, &user) });
    system::window();
}
fn log(server: &str, place: &str, user: &str) {
    std::thread::sleep(Duration::from_millis(400));
    let mut f = std::fs::File::create(format!("{}/0.1_Player_{}_last.log", std::env::var("TB_FAKE_LOGS").unwrap(), std::process::id())).unwrap();
    writeln!(f, "x [FLog::Output] ! Joining game '{server}' place {place} at 10.0.0.1").unwrap();
    writeln!(f, "x [FLog::GameJoinLoadTime] Report game_join_loadtime: placeid:{place}, userid:{user}, end").unwrap();
}
#[cfg(windows)]
mod system {
    use std::{ptr::null, time::Duration};
    use tb::win::wide;
    use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};

    pub fn lock(link: &str) {
        unsafe {
            let tray = CreateMutexW(null(), 0, wide("Local\\TBTEST_tray").as_ptr());
            let taken = GetLastError() == ERROR_ALREADY_EXISTS;
            if link == "--launch-to-tray" { println!("ready"); std::thread::sleep(Duration::from_secs(60)); }
            if taken { std::process::exit(3) } // the tray process takes the launch over
            CloseHandle(tray);
            let event = CreateEventW(null(), 0, 0, wide("Local\\TBTEST_singletonEvent").as_ptr());
            if GetLastError() == ERROR_ALREADY_EXISTS { SetEvent(event); std::thread::sleep(Duration::from_millis(200)); } // the older window quits
            CreateMutexW(null(), 0, wide("Local\\TBTEST_singletonMutex").as_ptr());
            let e = event as usize;
            std::thread::spawn(move || if WaitForSingleObject(e as _, INFINITE) == WAIT_OBJECT_0 { std::process::exit(4) });
        }
    }
    /// Normal window that does not want to be smaller than 800 x 600. With TB_FAKE_STUBBORN it grows back by itself.
    pub fn window() {
        unsafe extern "system" fn on(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
            unsafe {
                if m == WM_GETMINMAXINFO { let i = &mut *(b as *mut MINMAXINFO); i.ptMinTrackSize = POINT { x: 800, y: 600 }; return 0; }
                if m == WM_WINDOWPOSCHANGED && std::env::var_os("TB_FAKE_STUBBORN").is_some() {
                    let p = &*(b as *const WINDOWPOS);
                    if p.cx < 800 || p.cy < 600 { SetWindowPos(w, std::ptr::null_mut(), 0, 0, p.cx.max(800), p.cy.max(600), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); return 0; }
                }
                DefWindowProcW(w, m, a, b)
            }
        }
        unsafe {
            let name = wide("FakeRoblox");
            let mut c: WNDCLASSW = std::mem::zeroed();
            c.lpfnWndProc = Some(on);
            c.lpszClassName = name.as_ptr();
            RegisterClassW(&c);
            CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, name.as_ptr(), name.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, -6000, 0, 900, 700, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), null());
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
        }
    }
}
#[cfg(target_os = "macos")]
mod system {
    use std::time::Duration;
    use tao::{dpi::{LogicalPosition, LogicalSize}, event_loop::{ControlFlow, EventLoop}, window::WindowBuilder};

    /// On a Mac the newer one gives up while the name is taken.
    pub fn lock(link: &str) {
        if link == "--launch-to-tray" { println!("ready"); std::thread::sleep(Duration::from_secs(60)); }
        if unsafe { libc::sem_open(c"/TBTEST_uniq".as_ptr(), libc::O_CREAT | libc::O_EXCL, 0o600, 0) } == libc::SEM_FAILED { std::process::exit(4); }
    }
    pub fn window() {
        let events = EventLoop::new();
        let b = WindowBuilder::new().with_title("FakeRoblox").with_focused(false).with_position(LogicalPosition::new(100.0, 100.0)).with_inner_size(LogicalSize::new(900.0, 672.0));
        let b = if std::env::var_os("TB_FAKE_STUBBORN").is_some() { b.with_min_inner_size(LogicalSize::new(800.0, 572.0)) } else { b };
        let w = b.build(&events).unwrap();
        events.run(move |_, _, flow| { _ = &w; *flow = ControlFlow::Wait; })
    }
}
