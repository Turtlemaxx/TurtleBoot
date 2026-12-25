//! Everything that talks to macOS directly. Same functions as `win.rs`, so the rest of the app is shared.
//! A "window" is the number of its process here, because every Roblox has one window.
use crate::{export, sort::{self, Tile}};
use core_foundation::{array::{CFArray, CFArrayRef}, base::{CFType, CFTypeRef, TCFType}, boolean::CFBoolean, dictionary::{CFDictionary, CFDictionaryRef}, number::CFNumber, string::{CFString, CFStringRef}};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication, NSScreen};
use std::{collections::HashMap, ffi::{CString, c_char, c_int, c_void}, io::{Read, Write}, mem::{size_of, zeroed}, path::{Path, PathBuf}, process::Command, ptr::{null, null_mut}, sync::Mutex, time::Duration};

// ---------- encryption ----------
/// Locks data with a key that lies in the keychain of this user.
pub fn seal(data: &[u8]) -> Option<Vec<u8>> { export::lock(&key(true)?, data, b"TurtleBoot sign-in") }
pub fn unseal(data: &[u8]) -> Option<Vec<u8>> { export::unlock(&key(false)?, data, b"TurtleBoot sign-in") }
/// Only makes a new key when there is none. If the keychain says no, the old one must stay.
fn key(make: bool) -> Option<[u8; 32]> {
    use security_framework::passwords::{get_generic_password, set_generic_password};
    static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
    let mut known = KEY.lock().unwrap_or_else(|e| e.into_inner());
    if known.is_none() {
        *known = match get_generic_password("TurtleBoot", "sign-ins") {
            Ok(k) => k.try_into().ok(),
            Err(e) if make && e.code() == -25300 => { let k: [u8; 32] = export::random(); set_generic_password("TurtleBoot", "sign-ins", &k).ok().map(|()| k) }
            Err(_) => None,
        };
    }
    *known
}

// ---------- processes ----------
#[derive(Clone, Debug)]
pub struct Proc { pub pid: u32, /// Unix time in ms. With the pid it names one process for good.
    pub started: i64, pub window: Option<isize>, /// `None` when macOS does not let us look.
    pub line: Option<String> }

pub fn processes(exe: &str) -> Vec<Proc> {
    let mut pids = vec![0i32; 16384];
    // SAFETY: the buffer is as large as we say.
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * 4) as c_int) };
    pids.truncate(n.max(0) as usize);
    pids.retain(|p| *p > 0 && path(*p).is_some_and(|x| x.file_name().is_some_and(|f| f == exe)));
    if pids.is_empty() { return vec![]; }
    let windows = windows();
    pids.into_iter().filter_map(|p| Some(Proc { pid: p as u32, started: started(p)?, line: line(p), window: windows.contains_key(&p).then_some(p as isize) })).collect()
}
fn path(pid: i32) -> Option<PathBuf> {
    let mut b = vec![0u8; 4096];
    let n = unsafe { libc::proc_pidpath(pid, b.as_mut_ptr().cast(), b.len() as u32) };
    (n > 0).then(|| PathBuf::from(String::from_utf8_lossy(&b[..n as usize]).into_owned()))
}
/// `None` once the process has ended.
fn started(pid: i32) -> Option<i64> {
    unsafe {
        let mut i: libc::proc_bsdinfo = zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as c_int;
        (libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut i).cast(), size) == size).then(|| (i.pbi_start_tvsec * 1000 + i.pbi_start_tvusec / 1000) as i64)
    }
}
/// The arguments of a process, separated by spaces.
fn line(pid: i32) -> Option<String> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size = 0;
    // SAFETY: the first call tells the size, the second fills a buffer of that size.
    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 3, null_mut(), &mut size, null_mut(), 0) != 0 || size < 4 { return None; }
        let mut b = vec![0u8; size];
        if libc::sysctl(mib.as_mut_ptr(), 3, b.as_mut_ptr().cast(), &mut size, null_mut(), 0) != 0 || size < 4 { return None; }
        let count = i32::from_ne_bytes(b[..4].try_into().ok()?) as usize;
        // the path comes first, then some zeros, then the arguments, then the environment
        let rest = &b[4..size];
        let rest = &rest[rest.iter().position(|c| *c == 0)?..];
        let rest = &rest[rest.iter().position(|c| *c != 0)?..];
        Some(rest.split(|c| *c == 0).take(count).map(String::from_utf8_lossy).collect::<Vec<_>>().join(" "))
    }
}
/// Memory in MB, counted like Activity Monitor does.
pub fn memory(pid: u32) -> u32 {
    unsafe {
        let mut i: libc::rusage_info_v4 = zeroed();
        if libc::proc_pid_rusage(pid as c_int, libc::RUSAGE_INFO_V4, (&raw mut i).cast()) != 0 { return 0; }
        (i.ri_phys_footprint / 1_048_576) as u32
    }
}
/// Ends a process, but only if it is still the one we saw. Asks first, then insists.
pub fn end(pid: u32, since: i64) -> bool {
    let pid = pid as i32;
    let there = || started(pid) == Some(since);
    if !there() { return false; }
    for (signal, turns) in [(libc::SIGTERM, 30), (libc::SIGKILL, 40)] {
        if unsafe { libc::kill(pid, signal) } != 0 { return !there(); }
        for _ in 0..turns { std::thread::sleep(Duration::from_millis(50)); if !there() { return true; } }
    }
    false
}
/// Starts a program that is on its own: it stays when the app quits, and macOS asks for the microphone in its name, not in ours.
pub fn spawn(exe: &Path, args: &[&str]) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let bad = |_| std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let exe = CString::new(exe.as_os_str().as_bytes()).map_err(bad)?;
    let args: Vec<CString> = args.iter().map(|a| CString::new(*a)).collect::<Result<_, _>>().map_err(bad)?;
    let argv: Vec<*mut c_char> = std::iter::once(&exe).chain(&args).map(|a| a.as_ptr().cast_mut()).chain([null_mut()]).collect();
    // SAFETY: all strings outlive the call, and both helpers are set up before and freed after it.
    let (r, pid) = unsafe {
        let mut attr: libc::posix_spawnattr_t = zeroed();
        let mut files: libc::posix_spawn_file_actions_t = zeroed();
        libc::posix_spawnattr_init(&mut attr);
        libc::posix_spawn_file_actions_init(&mut files);
        libc::posix_spawnattr_setflags(&mut attr, libc::POSIX_SPAWN_SETPGROUP as _);
        libc::posix_spawnattr_setpgroup(&mut attr, 0);
        let own = libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_spawnattrs_setdisclaim".as_ptr());
        if !own.is_null() { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut libc::posix_spawnattr_t, c_int) -> c_int>(own)(&mut attr, 1); }
        for f in 0..3 { libc::posix_spawn_file_actions_addopen(&mut files, f, c"/dev/null".as_ptr(), if f == 0 { libc::O_RDONLY } else { libc::O_WRONLY }, 0); }
        let mut pid = 0;
        let r = libc::posix_spawn(&mut pid, exe.as_ptr(), &files, &attr, argv.as_ptr(), *libc::_NSGetEnviron());
        libc::posix_spawnattr_destroy(&mut attr);
        libc::posix_spawn_file_actions_destroy(&mut files);
        (r, pid)
    };
    if r != 0 { return Err(std::io::Error::from_raw_os_error(r)); }
    std::thread::spawn(move || unsafe { libc::waitpid(pid, null_mut(), 0) }); // so nothing is left of it when it ends
    Ok(())
}

// ---------- windows ----------
#[repr(C)] #[derive(Clone, Copy, Default)] struct Point { x: f64, y: f64 }
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" { fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> CFArrayRef; }
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrustedWithOptions(o: CFDictionaryRef) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementSetMessagingTimeout(e: CFTypeRef, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(e: CFTypeRef, name: CFStringRef, out: *mut CFTypeRef) -> i32;
    fn AXUIElementSetAttributeValue(e: CFTypeRef, name: CFStringRef, value: CFTypeRef) -> i32;
    fn AXUIElementPerformAction(e: CFTypeRef, name: CFStringRef) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
}
/// The main window of every process: the largest one that can be seen, otherwise a minimized one.
fn windows() -> HashMap<i32, Tile> {
    let mut map: HashMap<i32, (bool, i32, Tile)> = HashMap::new();
    // SAFETY: the list belongs to us and holds dictionaries.
    let l: CFArray<CFDictionary<CFString, CFType>> = unsafe {
        let l = CGWindowListCopyWindowInfo(1 << 4, 0); // everything but the desktop
        if l.is_null() { return HashMap::new(); }
        CFArray::wrap_under_create_rule(l)
    };
    for w in l.iter() {
        let num = |k: &str| w.find(CFString::new(k)).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_f64());
        if num("kCGWindowLayer") != Some(0.0) || num("kCGWindowAlpha") == Some(0.0) { continue; }
        let (Some(pid), Some(b)) = (num("kCGWindowOwnerPID"), w.find(CFString::new("kCGWindowBounds")).and_then(|v| v.downcast::<CFDictionary>())) else { continue };
        let side = |k: &'static str| { let k = CFString::new(k); b.find(k.as_CFTypeRef()).and_then(|v| unsafe { CFType::wrap_under_get_rule(*v) }.downcast::<CFNumber>()).and_then(|n| n.to_f64()).unwrap_or(0.0) as i32 };
        let t = Tile { x: side("X"), y: side("Y"), w: side("Width"), h: side("Height") };
        let seen = w.find(CFString::new("kCGWindowIsOnscreen")).and_then(|v| v.downcast::<CFBoolean>()).is_some_and(bool::from);
        // macOS gives some programs a helper window of this size that nobody ever sees
        if t.w < 200 || t.h < 150 || !seen && (t.w, t.h) == (500, 500) { continue; }
        let new = (seen, t.w * t.h, t);
        let old = map.entry(pid as i32).or_insert(new);
        if (new.0, new.1) > (old.0, old.1) { *old = new; }
    }
    map.into_iter().map(|(p, w)| (p, w.2)).collect()
}
pub fn show(w: isize) {
    if w == std::process::id() as isize && let Some(m) = MainThreadMarker::new() {
        for w in NSApplication::sharedApplication(m).windows().iter() { if w.isMiniaturized() { w.deminiaturize(None); } }
    }
    if let Some(a) = NSRunningApplication::runningApplicationWithProcessIdentifier(w as i32) {
        a.unhide();
        a.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
    }
}
/// Hides the app like Cmd+H. A click on its icon in the Dock brings it back.
pub fn hide(_: isize) { if let Some(m) = MainThreadMarker::new() { NSApplication::sharedApplication(m).hide(None); } }
/// The screen a window is on, without menu bar and Dock.
pub fn screen(w: isize) -> Option<Tile> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    let top = screens.iter().next()?.frame().size.height; // macOS counts from the bottom here
    let to = |r: objc2_foundation::NSRect| Tile { x: r.origin.x as i32, y: (top - r.origin.y - r.size.height) as i32, w: r.size.width as i32, h: r.size.height as i32 };
    let c = frame(w).map_or((0, 0), |(t, _)| (t.x + t.w / 2, t.y + t.h / 2));
    let on = screens.iter().find(|s| { let t = to(s.frame()); c.0 >= t.x && c.0 < t.x + t.w && c.1 >= t.y && c.1 < t.y + t.h }).or_else(|| screens.iter().next())?;
    Some(to(on.visibleFrame()))
}
pub fn frame(w: isize) -> Option<(Tile, Tile)> { windows().get(&(w as i32)).map(|t| (*t, *t)) }
/// macOS only lets an app move the windows of others after the user allowed it. Asks for that once.
pub fn may_sort() -> bool {
    let ask = CFDictionary::from_CFType_pairs(&[(CFString::new("AXTrustedCheckOptionPrompt"), CFBoolean::true_value())]);
    unsafe { AXIsProcessTrustedWithOptions(ask.as_concrete_TypeRef()) != 0 }
}
fn put(l: &[(isize, Tile)]) {
    let set = |w: &CFType, k: &str, v: CFTypeRef| unsafe { AXUIElementSetAttributeValue(w.as_CFTypeRef(), CFString::new(k).as_concrete_TypeRef(), v) };
    for (pid, t) in l.iter().rev() {
        // SAFETY: every object that is created here is wrapped, so it is freed again.
        unsafe {
            let app = CFType::wrap_under_create_rule(AXUIElementCreateApplication(*pid as i32));
            AXUIElementSetMessagingTimeout(app.as_CFTypeRef(), 1.0); // a hanging Roblox must not hold up the others
            let mut v = null();
            if AXUIElementCopyAttributeValue(app.as_CFTypeRef(), CFString::new("AXWindows").as_concrete_TypeRef(), &mut v) != 0 || v.is_null() { continue; }
            let Some(all) = CFType::wrap_under_create_rule(v).downcast_into::<CFArray>() else { continue };
            let Some(w) = all.iter().next().map(|w| CFType::wrap_under_get_rule(*w)) else { continue };
            let no = CFBoolean::false_value();
            set(&w, "AXFullScreen", no.as_CFTypeRef());
            set(&w, "AXMinimized", no.as_CFTypeRef());
            let at = CFType::wrap_under_create_rule(AXValueCreate(1, (&raw const *&Point { x: t.x.into(), y: t.y.into() }).cast()));
            let size = CFType::wrap_under_create_rule(AXValueCreate(2, (&raw const *&Point { x: t.w.into(), y: t.h.into() }).cast()));
            // twice, because macOS cuts a window that would leave the screen on the way
            for _ in 0..2 { set(&w, "AXPosition", at.as_CFTypeRef()); set(&w, "AXSize", size.as_CFTypeRef()); }
            AXUIElementPerformAction(w.as_CFTypeRef(), CFString::new("AXRaise").as_concrete_TypeRef());
        }
    }
    std::thread::sleep(Duration::from_millis(400));
}
/// Sorts the windows over the area. True if they fit side by side, false if they had to overlap.
pub fn arrange(windows: &[isize], area: Tile) -> bool { sort::arrange(windows, area, &put, &|w| Some(frame(w)?.1)) }
pub fn may_come_forward(_: u32) {}
/// Opens a web page in the normal browser.
pub fn browse(url: &str) { _ = Command::new("/usr/bin/open").arg(url).status(); }
/// True for the first copy of the app. A second one shows the first instead.
pub fn only_one(_: &str, _: &str) -> bool {
    use std::os::fd::AsRawFd;
    let dir = crate::store::folder();
    _ = std::fs::create_dir_all(&dir);
    let Ok(mut f) = std::fs::File::options().read(true).write(true).create(true).truncate(false).open(dir.join("running")) else { return true };
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let mut s = String::new();
        _ = f.read_to_string(&mut s);
        if let Ok(pid) = s.trim().parse() { show(pid); }
        return false;
    }
    _ = f.set_len(0); _ = write!(f, "{}", std::process::id());
    std::mem::forget(f); // the lock stays until the app ends
    true
}
/// The app window counts under our own process number.
pub fn own_window(_: &eframe::CreationContext) -> isize { std::process::id() as isize }

// ---------- the one-window lock of Roblox ----------
/// Removes the names of these semaphores, so the next Roblox thinks it is alone. The open ones keep running.
pub fn free_names(_: &[u32], names: &[String]) -> (usize, Vec<u32>) {
    (names.iter().filter(|n| CString::new(n.as_str()).is_ok_and(|n| unsafe { libc::sem_unlink(n.as_ptr()) } == 0)).count(), vec![])
}

// ---------- start with the Mac ----------
/// Adds or removes the app in the list macOS starts at login.
pub fn autostart(on: bool) -> bool {
    let Some(dir) = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/LaunchAgents")) else { return false };
    let file = dir.join("io.github.turtlemaxx.turtleboot.plist");
    if !on { return !file.exists() || std::fs::remove_file(file).is_ok(); }
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe = exe.to_string_lossy();
    if exe.contains("/AppTranslocation/") { return false; } // a throwaway path, until the app is moved to Applications
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
    let text = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>Label</key><string>io.github.turtlemaxx.turtleboot</string><key>ProgramArguments</key><array><string>{exe}</string><string>--tray</string></array><key>RunAtLoad</key><true/></dict></plist>
"#);
    std::fs::create_dir_all(dir).is_ok() && std::fs::write(file, text).is_ok()
}
