// Copyright (c) 2027 Bolle - https://github.com/Bolle1987
// Portions from trash 5.4.2, Copyright 2019 Artúr Barnabás Kovács (MIT, see ../LICENSE-trash.txt)

use super::*;
use crate::{io_code, path, run_batch, win32, Error};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_DIRECTORY, ERROR_INVALID_DATA, ERROR_INVALID_NAME, ERROR_NOT_FOUND,
    FILETIME, PROPERTYKEY, S_FALSE,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{
    BHID_EnumItems, PID_DISPLACED_DATE, PID_DISPLACED_FROM, PSGUID_DISPLACED,
    SIGDN_DESKTOPABSOLUTEPARSING,
};

const IID_ENUM: GUID = GUID::from_u128(0x70629033_e363_4a28_a567_0db78006e6d7);
const IID_ITEM2: GUID = GUID::from_u128(0x7e9fb0d3_919f_4307_ab2e_9b1860310c93);
const FILE_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x41cf5ae0_f75a_4806_bd87_59c7d9248eb9), pid: 100,
};
const LOCATION: PROPERTYKEY = PROPERTYKEY { fmtid: PSGUID_DISPLACED, pid: PID_DISPLACED_FROM };
const DELETED: PROPERTYKEY = PROPERTYKEY { fmtid: PSGUID_DISPLACED, pid: PID_DISPLACED_DATE };

#[repr(C)]
struct EnumVTable {
    base: IUnknown_Vtbl,
    next: unsafe extern "system" fn(Raw, u32, *mut Raw, *mut u32) -> HRESULT,
}

#[repr(C)]
struct Item2VTable {
    base: ShellItemVTable,
    get_property_store: usize,
    get_property_store_with_create_object: usize,
    get_property_store_for_keys: usize,
    get_property_description_list: usize,
    update: usize,
    get_property: usize,
    get_clsid: usize,
    get_file_time: unsafe extern "system" fn(Raw, *const PROPERTYKEY, *mut FILETIME) -> HRESULT,
    get_int32: usize,
    get_string: unsafe extern "system" fn(Raw, *const PROPERTYKEY, *mut *mut u16) -> HRESULT,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrashItem {
    pub id: OsString,
    pub name: OsString,
    pub original_parent: PathBuf,
    pub time_deleted: i64,
}

impl TrashItem {
    pub fn original_path(&self) -> PathBuf { self.original_parent.join(&self.name) }
}

unsafe fn string(call: impl FnOnce(*mut *mut u16) -> HRESULT) -> Result<OsString, HRESULT> {
    let mut text = null_mut();
    let status = call(&mut text);
    if status != S_OK { return Err(status); }
    if text.is_null() { return Err(E_POINTER); }
    unsafe {
        let mut length = 0;
        while *text.add(length) != 0 { length += 1; }
        let result = OsString::from_wide(std::slice::from_raw_parts(text, length));
        CoTaskMemFree(text.cast());
        Ok(result)
    }
}

pub unsafe fn recycle_id(item: *mut c_void) -> Result<OsString, Error> {
    if item.is_null() { return Err(Error::new(None, E_POINTER)); }
    let id = unsafe {
        let methods = &**item.cast::<*const ShellItemVTable>();
        string(|out| (methods.get_display_name)(item, SIGDN_DESKTOPABSOLUTEPARSING, out))
    }.map_err(|code| Error::new(None, code))?;
    if id.is_empty() { return Err(Error::new(None, win32(ERROR_INVALID_DATA))); }
    Ok(id)
}

fn describe(id: OsString, item: &Item) -> Result<TrashItem, HRESULT> {
    unsafe {
        let info = Interface::<Item2VTable>::obtain(|out| (item.methods().base.QueryInterface)(
            item.raw(), &IID_ITEM2, out))?;
        let name = string(|out| (info.methods().get_string)(info.raw(), &FILE_NAME, out))?;
        let parent = string(|out| (info.methods().get_string)(info.raw(), &LOCATION, out))?;
        let mut date = FILETIME::default();
        let status = (info.methods().get_file_time)(info.raw(), &DELETED, &mut date);
        if status != S_OK { return Err(status); }
        let time_deleted = (i64::from(date.dwHighDateTime) << 32) | i64::from(date.dwLowDateTime);
        let original_parent = PathBuf::from(parent);
        if name.is_empty() || !original_parent.is_absolute() { return Err(win32(ERROR_INVALID_DATA)); }
        Ok(TrashItem { id, name, original_parent, time_deleted })
    }
}

fn record<T>(entries: &mut HashMap<OsString, Option<T>>, id: OsString, value: T) {
    entries.entry(id).and_modify(|entry| *entry = None).or_insert(Some(value));
}

fn enumerate(bin: &Item, include: impl Fn(&OsString) -> bool) -> Result<HashMap<OsString, Option<Item>>, HRESULT> {
    let mut entries = HashMap::new();
    unsafe {
        let items = Interface::<EnumVTable>::obtain(|out| (bin.methods().bind_to_handler)(
            bin.raw(), null_mut(), &BHID_EnumItems, &IID_ENUM, out))?;
        loop {
            let mut count = 0;
            let mut ptr = null_mut();
            let status = (items.methods().next)(items.raw(), 1, &mut ptr, &mut count);
            if status == S_FALSE && count == 0 { return Ok(entries); }
            if status != S_OK { return Err(status); }
            let item = Item::obtain(|out| { *out = ptr; S_OK })?;
            if count != 1 { return Err(win32(ERROR_INVALID_DATA)); }
            if let Ok(id) = recycle_id(item.raw()) {
                if include(&id) { record(&mut entries, id, item); }
            }
        }
    }
}

pub fn list() -> Result<Vec<TrashItem>, Error> {
    let session = Session::open().map_err(|code| Error::new(None, code))?;
    let entries = enumerate(&session.bin, |_| true).map_err(|code| Error::new(None, code))?;
    Ok(entries.into_iter().filter_map(|(id, item)| describe(id, &item?).ok()).collect())
}

fn ensure_free(target: &Path) -> Result<(), HRESULT> {
    match std::fs::symlink_metadata(target) {
        Ok(_) => Err(win32(ERROR_ALREADY_EXISTS)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_code(error)),
    }
}

fn lock_parent(path: &Path) -> Result<Vec<File>, HRESULT> {
    let mut locks = Vec::new();
    for dir in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let lock = OpenOptions::new().access_mode(1).share_mode(3)
            .custom_flags(0x02000000 | 0x00200000).open(dir).map_err(io_code)?;
        let metadata = lock.metadata().map_err(io_code)?;
        if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
            return Err(win32(ERROR_DIRECTORY));
        }
        locks.push(lock);
    }
    Ok(locks)
}

struct Restore {
    source: Interface<TransferSourceVTable>,
    item: Item,
    parent: Item,
    name: Vec<u16>,
    _locks: Vec<File>,
}

impl Restore {
    fn prepare(info: &TrashItem, item: Item) -> Result<Self, HRESULT> {
        let target = info.original_path();
        if target.file_name() != Some(&info.name) || target.parent() != Some(&info.original_parent) {
            return Err(win32(ERROR_INVALID_NAME));
        }
        let locks = lock_parent(&info.original_parent)?;
        ensure_free(&target)?;
        let parent = Item::parse(&path::shell_path(&info.original_parent)?)?;
        let from = unsafe { Item::obtain(|out| (item.methods().get_parent)(item.raw(), out))? };
        let name = info.name.encode_wide().chain([0]).collect();
        Ok(Self { source: from.transfer_source()?, item, parent, name, _locks: locks })
    }

    fn perform(self) -> Result<(), HRESULT> {
        unsafe {
            Item::transferred(|out| (self.source.methods().move_item)(self.source.raw(), self.item.raw(),
                self.parent.raw(), self.name.as_ptr(), TSF_NORMAL as u32, out)).map(drop)
        }
    }
}

pub fn restore_all(items: Vec<TrashItem>) -> Result<(), Error> {
    if items.is_empty() { return Ok(()); }
    let session = Session::open().map_err(|code| Error::new(None, code))?;
    let ids: HashSet<_> = items.iter().map(|item| &item.id).collect();
    let mut actual = enumerate(&session.bin, |id| ids.contains(id)).map_err(|code| Error::new(None, code))?;
    let mut targets: Vec<Vec<u16>> = Vec::with_capacity(items.len());
    let mut moves = Vec::with_capacity(items.len());
    for item in items {
        let path = item.original_path();
        let Some(object) = actual.remove(&item.id) else {
            return Err(Error::new(Some(&path), win32(ERROR_NOT_FOUND)));
        };
        let object = object.ok_or_else(|| Error::new(Some(&path), win32(ERROR_INVALID_DATA)))?;
        let info = describe(item.id.clone(), &object).map_err(|code| Error::new(Some(&path), code))?;
        if info != item { return Err(Error::new(Some(&path), win32(ERROR_INVALID_DATA))); }
        let name = path::shell_path(&path).map_err(|code| Error::new(Some(&path), code))?;
        if !path::insert_name(&mut targets, name) {
            return Err(Error::new(Some(&path), win32(ERROR_ALREADY_EXISTS)));
        }
        let plan = Restore::prepare(&info, object).map_err(|code| Error::new(Some(&path), code))?;
        moves.push((path, plan));
    }
    run_batch(moves, Restore::perform)
}
