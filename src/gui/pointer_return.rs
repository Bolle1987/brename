// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_MOUSEMOVE, WM_NCDESTROY};

const SUBCLASS_ID: usize = 1;

thread_local! {
    static POINTER_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub(crate) fn watch(msg: *const c_void) -> bool {
    let (hwnd, message) = unsafe {
        let msg = &*msg.cast::<MSG>();
        (msg.hwnd, msg.message)
    };
    if message == WM_MOUSEMOVE {
        unsafe { SetWindowSubclass(hwnd, Some(repeat_move_after_leave), SUBCLASS_ID, 0) };
    }
    false
}

unsafe extern "system" fn repeat_move_after_leave(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, id: usize, _: usize) -> LRESULT {
    match msg {
        WM_MOUSELEAVE if POINTER_WINDOW.get() == hwnd => POINTER_WINDOW.set(null_mut()),
        WM_MOUSEMOVE if POINTER_WINDOW.replace(hwnd) != hwnd => {
            DefSubclassProc(hwnd, msg, wparam, one_pixel_beside(lparam));
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(repeat_move_after_leave), id);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

fn one_pixel_beside(position: LPARAM) -> LPARAM {
    let x = position as i16;
    let x = if x > 0 { x - 1 } else { x + 1 };
    position & !0xffff | x as u16 as LPARAM
}
