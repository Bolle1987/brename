// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use eframe::egui;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const CACHE_LIMIT: usize = 256;

#[derive(Default)]
struct ExtensionCache<T> {
    entries: HashMap<String, (u64, T)>,
    clock: u64,
}

impl<T: Clone> ExtensionCache<T> {
    fn get_or_load(&mut self, key: String, load: impl FnOnce(&str) -> T) -> T {
        self.clock += 1;
        if let Some((last_used, value)) = self.entries.get_mut(&key) {
            *last_used = self.clock;
            return value.clone();
        }
        if self.entries.len() >= CACHE_LIMIT {
            let oldest = self.entries.iter().min_by_key(|(_, (last_used, _))| *last_used).map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                self.entries.remove(&oldest);
            }
        }
        let value = load(&key);
        self.entries.insert(key, (self.clock, value.clone()));
        value
    }
}

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static CACHE: RefCell<ExtensionCache<Option<egui::TextureHandle>>> = RefCell::default();
    static TYPES: RefCell<ExtensionCache<String>> = RefCell::default();
}

pub fn set_enabled(on: bool) {
    ENABLED.set(on);
}

pub fn get(ctx: &egui::Context, dir: bool, name: &str) -> Option<egui::TextureHandle> {
    if !ENABLED.get() {
        return None;
    }
    CACHE.with_borrow_mut(|c| c.get_or_load(key(dir, name), |ext| load(ctx, dir, ext)))
}

/// Also while the icons are off.
pub fn type_name(name: &str) -> String {
    TYPES.with_borrow_mut(|c| c.get_or_load(key(false, name), load_type))
}

fn load_type(ext: &str) -> String {
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES};
    let name: Vec<u16> = format!("file{ext}").encode_utf16().chain(std::iter::once(0)).collect();
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe { SHGetFileInfoW(name.as_ptr(), FILE_ATTRIBUTE_NORMAL, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) };
    if ok == 0 {
        return String::new();
    }
    let len = info.szTypeName.iter().position(|&c| c == 0).unwrap_or(info.szTypeName.len());
    String::from_utf16_lossy(&info.szTypeName[..len])
}

fn key(dir: bool, name: &str) -> String {
    if dir {
        return "/".to_string();
    }
    name.rfind('.').filter(|&i| i > 0).map(|i| name[i..].to_lowercase()).unwrap_or_default()
}

fn load(ctx: &egui::Context, dir: bool, ext: &str) -> Option<egui::TextureHandle> {
    let (size, rgba) = icon_rgba(dir, ext)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba);
    Some(ctx.load_texture(format!("shell-icon{ext}"), image, egui::TextureOptions::LINEAR))
}

fn icon_rgba(dir: bool, ext: &str) -> Option<(usize, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let name: Vec<u16> = if dir { "folder".to_string() } else { format!("file{ext}") }.encode_utf16().chain(std::iter::once(0)).collect();
    let attr = if dir { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe { SHGetFileInfoW(name.as_ptr(), attr, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES) };
    if ok == 0 || info.hIcon.is_null() {
        return None;
    }
    let mut ii: ICONINFO = unsafe { std::mem::zeroed() };
    let got = unsafe { GetIconInfo(info.hIcon, &mut ii) } != 0;
    let result = (|| {
        if !got || ii.hbmColor.is_null() {
            return None;
        }
        let mut bm: BITMAP = unsafe { std::mem::zeroed() };
        if unsafe { GetObjectW(ii.hbmColor, std::mem::size_of::<BITMAP>() as i32, (&mut bm as *mut BITMAP).cast()) } == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || w != h || w > 256 {
            return None;
        }
        // Top-down rows of 32 bits, blue first.
        let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..unsafe { std::mem::zeroed() } };
        let n = (w * h) as usize;
        let mut px = vec![0u8; n * 4];
        let mut mask = vec![0u8; n * 4];
        let dc = unsafe { GetDC(std::ptr::null_mut()) };
        let rows = unsafe { GetDIBits(dc, ii.hbmColor, 0, h as u32, px.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) };
        let mask_rows = if ii.hbmMask.is_null() { 0 } else { unsafe { GetDIBits(dc, ii.hbmMask, 0, h as u32, mask.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) } };
        unsafe { ReleaseDC(std::ptr::null_mut(), dc) };
        if rows == 0 {
            return None;
        }
        // Old icons carry no alpha: then the mask says what is transparent.
        let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = if mask_rows != 0 && mask[i * 4] != 0 { 0 } else { 255 };
            }
        }
        Some((w as usize, px))
    })();
    unsafe {
        if !ii.hbmColor.is_null() {
            DeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.is_null() {
            DeleteObject(ii.hbmMask);
        }
        DestroyIcon(info.hIcon);
    }
    result
}
