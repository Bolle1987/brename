// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowRect, IsIconic, IsZoomed, PostMessageW, SetWindowPos, SIZE_RESTORED, SWP_NOACTIVATE, SWP_NOZORDER, WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCDESTROY, WM_SIZE,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub const MIN_INNER_SIZE: [f32; 2] = [800.0, 480.0];

pub fn watch(cc: &eframe::CreationContext) {
    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(window) = handle.as_raw() {
            unsafe { SetWindowSubclass(window.hwnd.get() as HWND, Some(screen_change), 1, 0) };
        }
    }
}

unsafe extern "system" fn screen_change(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, id: usize, state: usize) -> LRESULT {
    const FIT: u32 = WM_APP + 27;
    const MOVING: usize = 1;
    const DISPLAY: usize = 2;
    const DPI: usize = 3;
    match msg {
        WM_ENTERSIZEMOVE => {
            SetWindowSubclass(hwnd, Some(screen_change), id, MOVING);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            PostMessageW(hwnd, FIT, if msg == WM_DPICHANGED { DPI } else { DISPLAY }, 0);
        }
        WM_SIZE if wparam == SIZE_RESTORED as usize && (lparam as u16 == 0 || (lparam >> 16) as u16 == 0) => {
            PostMessageW(hwnd, FIT, DISPLAY, 0);
        }
        FIT if state != 0 => {
            SetWindowSubclass(hwnd, Some(screen_change), id, state.max(wparam));
            return 0;
        }
        FIT => {
            fit_window(hwnd, wparam == DPI);
            return 0;
        }
        WM_EXITSIZEMOVE => {
            SetWindowSubclass(hwnd, Some(screen_change), id, 0);
            if state > MOVING {
                PostMessageW(hwnd, FIT, state, 0);
            }
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(screen_change), id);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe fn fit_window(hwnd: HWND, dpi_changed: bool) {
    if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
        return;
    }
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut rect = RECT::default();
    let mut client = RECT::default();
    if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(hwnd, &mut rect) == 0 || GetClientRect(hwnd, &mut client) == 0 {
        return;
    }
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let [min_w, min_h] = MIN_INNER_SIZE.map(|n| (n * scale).round() as i32);
    let frame_width = rect.right - rect.left - client.right;
    if client.right >= min_w && client.bottom >= min_h && visible_frame_fits(rect, info.rcWork, frame_width / 2) {
        return;
    }
    let minimum = [min_w + frame_width, min_h + rect.bottom - rect.top - client.bottom];
    if let Some([x, y, w, h]) = fit(rect, info.rcWork, dpi_changed, minimum) {
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

fn visible_frame_fits(rect: RECT, work: RECT, border: i32) -> bool {
    rect.left + border >= work.left && rect.top >= work.top && rect.right - border <= work.right && rect.bottom - border <= work.bottom
}

fn fit(rect: RECT, work: RECT, dpi_changed: bool, [min_w, min_h]: [i32; 2]) -> Option<[i32; 4]> {
    let w = (rect.right - rect.left).max(min_w).min(work.right - work.left);
    let h = (rect.bottom - rect.top).max(min_h).min(work.bottom - work.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    if !dpi_changed && w == rect.right - rect.left && h == rect.bottom - rect.top &&
        rect.right.min(work.right) - rect.left.max(work.left) >= 100 && rect.top >= work.top && rect.top + 30 <= work.bottom {
        return None;
    }
    let x = rect.left.clamp(work.left, work.right - w);
    let y = rect.top.clamp(work.top, work.bottom - h);
    (x != rect.left || y != rect.top || x + w != rect.right || y + h != rect.bottom).then_some([x, y, w, h])
}

/// In points (pixels divided by the scaling of that screen), as [left, top, right, bottom].
pub fn screens() -> Vec<[f32; 4]> {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data as *mut Vec<[f32; 4]>) };
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
            let (mut dx, mut dy) = (96u32, 96u32);
            unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let s = dx.max(96) as f32 / 96.0;
            let r = info.rcWork;
            out.push([r.left as f32 / s, r.top as f32 / s, r.right as f32 / s, r.bottom as f32 / s]);
        }
        1
    }
    let mut out: Vec<[f32; 4]> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut out as *mut _ as LPARAM) };
    out
}

pub fn reachable([x, y, w, _]: [f32; 4], screens: &[[f32; 4]]) -> bool {
    screens.is_empty() || screens.iter().any(|s| x + w - 100.0 > s[0] && x + 100.0 < s[2] && y + 10.0 > s[1] && y + 30.0 < s[3])
}
