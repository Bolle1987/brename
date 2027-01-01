// Copyright (c) 2027 Bolle - https://github.com/Bolle1987
// Portions from trash 5.4.2, Copyright 2019 Artúr Barnabás Kovács (MIT, see ../LICENSE-trash.txt)

use crate::{io_code, win32};
use std::ffi::{c_void, OsString};
use std::fs::File;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::ptr::{null, null_mut, NonNull};
use windows_sys::core::{GUID, HRESULT, IUnknown_Vtbl};
use windows_sys::Win32::Foundation::{ERROR_FILE_INVALID, E_INVALIDARG, E_POINTER, S_OK};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::Shell::{
    BHID_Transfer, COPYENGINE_S_DONT_PROCESS_CHILDREN, FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
    SHGetKnownFolderItem, TSF_NORMAL,
};

const IID_SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const IID_TRANSFER_SOURCE: GUID = GUID::from_u128(0x00adb003_bde9_45c6_8e29_d09f9353e108);

type Raw = *mut c_void;

#[repr(C)]
struct ShellItemVTable {
    base: IUnknown_Vtbl,
    bind_to_handler: unsafe extern "system" fn(Raw, Raw, *const GUID, *const GUID, *mut Raw) -> HRESULT,
    get_parent: unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT,
    get_display_name: unsafe extern "system" fn(Raw, i32, *mut *mut u16) -> HRESULT,
    get_attributes: usize,
    compare: usize,
}

#[repr(C)]
struct TransferSourceVTable {
    base: IUnknown_Vtbl,
    advise: usize,
    unadvise: usize,
    set_properties: usize,
    open_item: usize,
    move_item: unsafe extern "system" fn(Raw, Raw, Raw, *const u16, u32, *mut Raw) -> HRESULT,
    recycle_item: unsafe extern "system" fn(Raw, Raw, Raw, u32, *mut Raw) -> HRESULT,
}

struct Interface<T>(NonNull<*const T>);

impl<T> Interface<T> {
    unsafe fn obtain(call: impl FnOnce(*mut Raw) -> HRESULT) -> Result<Self, HRESULT> {
        let mut ptr = null_mut();
        let status = call(&mut ptr);
        if status < 0 { return Err(status); }
        let interface = Self(NonNull::new(ptr.cast()).ok_or(E_POINTER)?);
        if status != S_OK { return Err(status); }
        Ok(interface)
    }

    fn raw(&self) -> Raw { self.0.as_ptr().cast() }

    fn methods(&self) -> &T { unsafe { &**self.0.as_ptr() } }
}

impl<T> Drop for Interface<T> {
    fn drop(&mut self) {
        unsafe { ((**self.raw().cast::<*const IUnknown_Vtbl>()).Release)(self.raw()); }
    }
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self, HRESULT> {
        let status = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        if status < 0 { Err(status) } else { Ok(Self) }
    }
}

impl Drop for Apartment {
    fn drop(&mut self) { unsafe { CoUninitialize(); } }
}

type Item = Interface<ShellItemVTable>;

pub(crate) struct Session {
    bin: Item,
    _apartment: Apartment,
}

impl Session {
    pub(crate) fn open() -> Result<Self, HRESULT> {
        let apartment = Apartment::enter()?;
        let bin = unsafe {
            Item::obtain(|out| SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder,
                KF_FLAG_DEFAULT, null_mut(), &IID_SHELL_ITEM, out))?
        };
        Ok(Self { bin, _apartment: apartment })
    }
}

impl Item {
    unsafe fn transferred(call: impl FnOnce(*mut Raw) -> HRESULT) -> Result<Self, HRESULT> {
        unsafe {
            Self::obtain(|out| match call(out) {
                COPYENGINE_S_DONT_PROCESS_CHILDREN => S_OK,
                status => status,
            })
        }
    }

    fn parse(name: &[u16]) -> Result<Self, HRESULT> {
        if name.last() != Some(&0) { return Err(E_INVALIDARG); }
        unsafe {
            Self::obtain(|out| SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &IID_SHELL_ITEM, out))
        }
    }

    fn transfer_source(&self) -> Result<Interface<TransferSourceVTable>, HRESULT> {
        unsafe {
            Interface::obtain(|out| (self.methods().bind_to_handler)(self.raw(), null_mut(),
                &BHID_Transfer, &IID_TRANSFER_SOURCE, out))
        }
    }
}

fn open_entry(path: &OsString) -> Result<File, HRESULT> {
    File::options().access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path).map_err(io_code)
}

fn file_id(file: &File) -> Result<(u32, u32, u32), HRESULT> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io_code(std::io::Error::last_os_error()));
    }
    if info.nFileIndexHigh == 0 && info.nFileIndexLow == 0 { return Err(win32(ERROR_FILE_INVALID)); }
    Ok((info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

pub(crate) struct Target {
    path: OsString,
    original: File,
    source: Interface<TransferSourceVTable>,
    item: Item,
}

impl Target {
    pub(crate) fn open(name: &[u16]) -> Result<Self, HRESULT> {
        let path = OsString::from_wide(name.strip_suffix(&[0]).ok_or(E_INVALIDARG)?);
        let original = open_entry(&path)?;
        let item = Item::parse(name)?;
        let parent = unsafe { Item::obtain(|out| (item.methods().get_parent)(item.raw(), out))? };
        Ok(Self { path, original, source: parent.transfer_source()?, item })
    }

    pub(crate) fn recycle(self, session: &Session) -> Result<(), HRESULT> {
        self.recycle_item(session).map(drop)
    }

    fn recycle_item(self, session: &Session) -> Result<Item, HRESULT> {
        let current = open_entry(&self.path)?;
        if file_id(&self.original)? != file_id(&current)? { return Err(win32(ERROR_FILE_INVALID)); }
        drop(current);
        drop(self.original);
        unsafe {
            Item::transferred(|out| (self.source.methods().recycle_item)(self.source.raw(),
                self.item.raw(), session.bin.raw(), TSF_NORMAL as u32, out))
        }
    }
}

#[cfg(feature = "restore")]
#[path = "restore.rs"]
pub(crate) mod restore;
