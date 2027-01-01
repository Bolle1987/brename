// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CharLowerBuffW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW, RegisterWindowMessageW, WM_CLOSE, WNDCLASSW,
};

// Class, message and title must match scripts/close_running.iss.
const CLASS: &str = concat!(env!("CARGO_PKG_NAME"), "-control\0");
const CLOSE_MESSAGE: &str = concat!(env!("CARGO_PKG_NAME"), "CloseForUpdate\0");
const BACKSLASH: u16 = b'\\' as u16;
const COLON: u16 = b':' as u16;

static CLOSE_ID: OnceLock<u32> = OnceLock::new();
static CLOSING: Mutex<Closing> = Mutex::new(Closing { requested: None, action: None });
// Must match CLOSE_GRACE_MS in scripts/close_running.iss.
const GRACE: Duration = Duration::from_secs(15);

type Action = Arc<dyn Fn() + Send + Sync>;

struct Closing {
    requested: Option<Instant>,
    action: Option<Action>,
}

impl Closing {
    fn request(&mut self, at: Instant) -> Option<Action> {
        self.requested = Some(at);
        self.action.clone()
    }

    fn set_action(&mut self, action: Action) -> Option<Action> {
        self.action = Some(Arc::clone(&action));
        self.requested.is_some_and(|at| at.elapsed() < GRACE).then_some(action)
    }
}

pub fn on_close(action: impl Fn() + Send + Sync + 'static) {
    let due = CLOSING.lock().unwrap().set_action(Arc::new(action));
    if let Some(action) = due {
        action();
    }
}

fn close() {
    let action = CLOSING.lock().unwrap().request(Instant::now());
    if let Some(action) = action {
        action();
    }
}

pub fn start() {
    std::thread::spawn(|| unsafe {
        let message: Vec<u16> = CLOSE_MESSAGE.encode_utf16().collect();
        let _ = CLOSE_ID.set(RegisterWindowMessageW(message.as_ptr()));
        let name: Vec<u16> = CLASS.encode_utf16().collect();
        let instance = GetModuleHandleW(null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(proc);
        class.hInstance = instance;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        let exe = std::env::current_exe().unwrap_or_default();
        let mut title = title_of(exe.parent().map(|dir| dir.as_os_str()).unwrap_or_default());
        title.push(0);
        // Not a message-only window, because FindWindowW does not see those.
        // No message filter exception: a program started as administrator stays out of reach of
        // programs without elevation, the setup included.
        let hwnd = CreateWindowExW(0, name.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        let mut message: MSG = std::mem::zeroed();
        while !hwnd.is_null() && GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    });
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if CLOSE_ID.get() == Some(&message) {
        close();
        return 0;
    }
    // The default destroys the window, and the setup would no longer find the running program.
    if message == WM_CLOSE {
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

// to_lowercase differs from CharLowerBuffW, which the setup uses, for a final sigma and for İ.
fn title_of(dir: &OsStr) -> Vec<u16> {
    let mut units: Vec<u16> = dir.encode_wide().collect();
    let len = units.iter().rposition(|unit| *unit != BACKSLASH).map_or(0, |last| last + 1);
    let root = len == 2 && units[1] == COLON && units.len() > len;
    units.truncate(if root { len + 1 } else { len });
    unsafe { CharLowerBuffW(units.as_mut_ptr(), units.len() as u32) };
    units
}
