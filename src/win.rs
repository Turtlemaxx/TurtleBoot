//! Everything that talks to Windows directly: encryption, processes, windows, registry.
use std::{collections::HashMap, ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}};
use crate::sort::{self, Tile};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::{DWMWA_BORDER_COLOR, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_WINDOW_CORNER_PREFERENCE, DwmGetWindowAttribute, DwmSetWindowAttribute}, Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow}},
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    System::{
        Diagnostics::ToolHelp::*, ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
        Registry::*, Threading::*,
    },
    UI::WindowsAndMessaging::*,
};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

// ---------- encryption ----------
/// Locks data to this Windows user. Another user or computer cannot open it.
pub fn seal(data: &[u8]) -> Option<Vec<u8>> { dpapi(data, true) }
pub fn unseal(data: &[u8]) -> Option<Vec<u8>> { dpapi(data, false) }
fn dpapi(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let salt = b"TurtleBoot sign-in";
    let blob = |d: &[u8]| CRYPT_INTEGER_BLOB { cbData: d.len() as u32, pbData: d.as_ptr().cast_mut() };
    let (input, salt) = (blob(data), blob(salt));
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: both input blobs outlive the call, and Windows fills `out` with memory that is freed below.
    unsafe {
        let ok = if lock { CryptProtectData(&input, null(), &salt, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) }
            else { CryptUnprotectData(&input, null_mut(), &salt, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        if ok == 0 { return None; }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        LocalFree(out.pbData.cast());
        Some(v)
    }
}

// ---------- processes ----------
/// Closes itself, so no path can leak a handle.
struct Handle(HANDLE);
impl Drop for Handle { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
fn open(pid: u32, access: u32) -> Option<Handle> {
    let h = unsafe { OpenProcess(access, 0, pid) };
    (!h.is_null()).then_some(Handle(h))
}

#[derive(Clone, Debug)]
pub struct Proc { pub pid: u32, /// Unix time in ms. With the pid it names one process for good.
    pub started: i64, pub window: Option<isize>, /// `None` when Windows does not let us look.
    pub line: Option<String> }

pub fn processes(exe: &str) -> Vec<Proc> {
    let mut pids = vec![];
    // SAFETY: plain snapshot walk, the entry has its size set as required.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return vec![]; }
        let snap = Handle(snap);
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap.0, &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe) { pids.push(e.th32ProcessID); }
            more = Process32NextW(snap.0, &mut e);
        }
    }
    if pids.is_empty() { return vec![]; }
    let windows = windows();
    pids.into_iter().map(|pid| {
        let h = open(pid, PROCESS_QUERY_LIMITED_INFORMATION);
        Proc { pid, started: h.as_ref().map_or(0, started), line: h.as_ref().and_then(command_line), window: windows.get(&pid).copied() }
    }).collect()
}
fn started(h: &Handle) -> i64 {
    unsafe {
        let mut t: [FILETIME; 4] = zeroed();
        let [a, b, c, d] = &mut t;
        if GetProcessTimes(h.0, a, b, c, d) == 0 { return 0; }
        ((i64::from(t[0].dwHighDateTime) << 32 | i64::from(t[0].dwLowDateTime)) - 116_444_736_000_000_000) / 10_000
    }
}
#[repr(C)] struct NtString { len: u16, max: u16, text: *const u16 }
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(process: HANDLE, class: u32, info: *mut c_void, len: u32, need: *mut u32) -> i32;
    fn NtQuerySystemInformation(class: u32, info: *mut c_void, len: u32, need: *mut u32) -> i32;
    fn NtQueryObject(object: HANDLE, class: u32, info: *mut c_void, len: u32, need: *mut u32) -> i32;
}
/// Reads the string that starts a buffer Windows filled. The buffer is made of u64, so it is aligned.
unsafe fn nt_string(buf: &[u64]) -> Option<String> {
    let s = unsafe { &*buf.as_ptr().cast::<NtString>() };
    if s.text.is_null() || s.len == 0 { return None; }
    Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(s.text, s.len as usize / 2) }))
}
fn command_line(h: &Handle) -> Option<String> {
    let mut buf = vec![0u64; 9000]; // 64 KB of text is the most a command line can have
    let mut need = 0;
    // SAFETY: class 60 writes an NtString followed by its text into the buffer.
    unsafe { (NtQueryInformationProcess(h.0, 60, buf.as_mut_ptr().cast(), buf.len() as u32 * 8, &mut need) >= 0).then(|| nt_string(&buf))? }
}
/// Private memory in MB.
pub fn memory(pid: u32) -> u32 {
    let Some(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return 0 };
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if GetProcessMemoryInfo(h.0, (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), size) == 0 { return 0; }
        (m.PrivateUsage / 1_048_576) as u32
    }
}
/// Ends a process, but only if it is still the one we saw.
pub fn end(pid: u32, since: i64) -> bool {
    let Some(h) = open(pid, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE) else { return false };
    if started(&h) != since { return false; }
    unsafe { TerminateProcess(h.0, 0) != 0 && WaitForSingleObject(h.0, 3000) == WAIT_OBJECT_0 }
}

// ---------- windows ----------
fn windows() -> HashMap<u32, isize> {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> i32 {
        unsafe {
            let mut r: RECT = zeroed();
            if IsWindowVisible(w) != 0 && GetWindow(w, GW_OWNER).is_null() && GetWindowRect(w, &mut r) != 0 && r.right > r.left && r.bottom > r.top {
                let mut pid = 0;
                GetWindowThreadProcessId(w, &mut pid);
                (*(out as *mut HashMap<u32, isize>)).entry(pid).or_insert(w as isize);
            }
        }
        1
    }
    let mut map = HashMap::new();
    // SAFETY: the map outlives the call, which runs `each` before it returns.
    unsafe { EnumWindows(Some(each), (&raw mut map) as LPARAM); }
    map
}
pub fn show(w: isize) {
    unsafe {
        let w = w as HWND;
        ShowWindow(w, if IsIconic(w) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(w);
    }
}
/// The screen a window is on, without the taskbar.
pub fn screen(w: isize) -> Option<Tile> {
    unsafe {
        let mut m: MONITORINFO = zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        (GetMonitorInfoW(MonitorFromWindow(w as HWND, MONITOR_DEFAULTTONEAREST), &mut m) != 0).then(|| tile(m.rcWork))
    }
}
fn tile(r: RECT) -> Tile { Tile { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top } }
/// The window as Windows counts it, and as one sees it. They differ by an invisible border.
pub fn frame(w: isize) -> Option<(Tile, Tile)> {
    unsafe {
        let (mut all, mut seen): (RECT, RECT) = (zeroed(), zeroed());
        if GetWindowRect(w as HWND, &mut all) == 0 { return None; }
        if DwmGetWindowAttribute(w as HWND, DWMWA_EXTENDED_FRAME_BOUNDS as _, (&raw mut seen).cast(), size_of::<RECT>() as u32) != 0 { seen = all; }
        Some((tile(all), tile(seen)))
    }
}
/// Puts windows on their places and in front, without waiting for one that hangs.
fn put(l: &[(isize, Tile)]) {
    for (w, t) in l.iter().rev() {
        let Some((all, seen)) = frame(*w) else { continue };
        let (left, top) = (seen.x - all.x, seen.y - all.y);
        // NOSENDCHANGING: Roblox is not asked, so it cannot insist on its smallest size
        unsafe { SetWindowPos(*w as HWND, HWND_TOP, t.x - left, t.y - top, t.w + all.w - seen.w, t.h + all.h - seen.h, SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOSENDCHANGING); }
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
}
/// Sorts the windows over the area. True if they fit side by side, false if they had to overlap.
pub fn arrange(windows: &[isize], area: Tile) -> bool {
    let mut resting = false;
    for w in windows { unsafe { if IsIconic(*w as HWND) != 0 || IsZoomed(*w as HWND) != 0 { resting = true; ShowWindowAsync(*w as HWND, SW_SHOWNOACTIVATE); } } }
    if resting { std::thread::sleep(std::time::Duration::from_millis(350)); }
    sort::arrange(windows, area, &put, &|w| Some(frame(w)?.1))
}
/// Lets a window of our own second program come to the front.
pub fn may_come_forward(pid: u32) { unsafe { AllowSetForegroundWindow(pid); } }
/// Windows lets us move other windows without asking.
pub fn may_sort() -> bool { true }
/// Opens a web page in the normal browser.
pub fn browse(url: &str) { unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL); } }
pub fn hide(w: isize) { unsafe { ShowWindow(w as HWND, SW_HIDE); } }
/// True for the first copy of the app. A second one shows the window of the first instead.
pub fn only_one(name: &str, title: &str) -> bool {
    unsafe {
        CreateMutexW(null(), 0, wide(name).as_ptr()); // kept until the app ends
        if GetLastError() != ERROR_ALREADY_EXISTS { return true; }
        let w = FindWindowW(wide("Window Class").as_ptr(), wide(title).as_ptr()); // so a folder with this name is not mistaken for the app
        if !w.is_null() { show(w as isize); }
        false
    }
}

// ---------- the one-window lock of Roblox ----------
#[repr(C)] #[derive(Clone, Copy)]
struct Entry { object: usize, pid: usize, handle: usize, access: u32, trace: u16, kind: u16, flags: u32, rest: u32 }

fn all_handles() -> Vec<Entry> {
    let mut len = 4 << 20;
    loop {
        let mut buf = vec![0u64; len / 8];
        let mut need = 0;
        // SAFETY: class 64 writes a count, one reserved word, then `count` entries.
        unsafe {
            let r = NtQuerySystemInformation(64, buf.as_mut_ptr().cast(), len as u32, &mut need);
            if r as u32 == 0xC000_0004 && len < 1 << 29 { len = (need as usize).max(len) + (1 << 20); continue; }
            if r < 0 { return vec![]; }
            let n = (buf[0] as usize).min((len - 16) / size_of::<Entry>());
            return std::slice::from_raw_parts(buf.as_ptr().add(2).cast::<Entry>(), n).to_vec();
        }
    }
}
/// Closes the named events and mutexes with these names inside other processes, so the next Roblox thinks it is alone.
/// Returns how many were closed, and the processes that did not let us in.
pub fn free_names(pids: &[u32], names: &[String]) -> (usize, Vec<u32>) {
    if pids.is_empty() { return (0, vec![]); }
    // SAFETY: handles are only closed in processes from `pids`, and only after their name matched.
    unsafe {
        // Own samples show which type numbers events and mutexes have. Asking other types for a name can hang.
        let samples = [Handle(CreateEventW(null(), 0, 0, null())), Handle(CreateMutexW(null(), 0, null()))];
        let all = all_handles();
        let me = GetCurrentProcessId() as usize;
        let kinds: Vec<u16> = all.iter().filter(|e| e.pid == me && samples.iter().any(|s| s.0 as usize == e.handle)).map(|e| e.kind).collect();
        let (mut closed, mut blocked) = (0, vec![]);
        let mut buf = vec![0u64; 512];
        for pid in pids {
            let Some(p) = open(*pid, PROCESS_DUP_HANDLE) else { blocked.push(*pid); continue };
            for e in all.iter().filter(|e| e.pid == *pid as usize && kinds.contains(&e.kind)) {
                let mut copy = null_mut();
                if DuplicateHandle(p.0, e.handle as HANDLE, GetCurrentProcess(), &mut copy, 0, 0, DUPLICATE_SAME_ACCESS) == 0 { continue; }
                let copy = Handle(copy);
                let mut need = 0;
                let ok = NtQueryObject(copy.0, 1, buf.as_mut_ptr().cast(), buf.len() as u32 * 8, &mut need) >= 0;
                let hit = ok && nt_string(&buf).is_some_and(|n| names.iter().any(|x| n.rsplit('\\').next() == Some(x)));
                drop(copy);
                if hit && DuplicateHandle(p.0, e.handle as HANDLE, null_mut(), null_mut(), 0, 0, DUPLICATE_CLOSE_SOURCE) != 0 { closed += 1; }
            }
        }
        (closed, blocked)
    }
}

// ---------- registry ----------
fn read(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 4096];
    let mut len = buf.len() as u32 * 2;
    let ok = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut len) } == 0;
    ok.then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
}
/// The command Windows runs for a Play button on the Roblox page.
pub fn play_command() -> Option<String> { read(HKEY_CLASSES_ROOT, r"roblox-player\shell\open\command", "") }
/// Adds or removes the app in the list Windows starts at sign-in.
pub fn autostart(on: bool) -> bool {
    let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Run"), wide("TurtleBoot"));
    unsafe {
        if !on { return matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()), 0 | ERROR_FILE_NOT_FOUND); }
        let Ok(exe) = std::env::current_exe() else { return false };
        let v = wide(&format!("\"{}\" --tray", exe.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2) == 0
    }
}

// ---------- the window of the app ----------
pub fn own_window(cc: &eframe::CreationContext) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) else { return 0 };
    round_corners(w.hwnd.get());
    w.hwnd.get()
}
/// Windows 11 rounds the frameless window and adds its shadow when asked to.
fn round_corners(window: isize) {
    let (round, border) = (2u32, 0x0026_2626u32); // DWMWCP_ROUND, 0x00BBGGRR
    for (key, value) in [(DWMWA_WINDOW_CORNER_PREFERENCE, &round), (DWMWA_BORDER_COLOR, &border)] {
        // SAFETY: the window is alive during creation and both attributes take one u32.
        unsafe { DwmSetWindowAttribute(window as _, key as _, std::ptr::from_ref(value).cast(), 4) };
    }
}
