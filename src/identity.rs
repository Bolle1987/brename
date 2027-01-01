// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FileId {
    Native(u64, [u8; 16]),
    Fat32(u32, [u8; 32]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum JournalId {
    Native(u64, [u8; 16]),
    Fat32(u32, u32, u32, u64),
}

fn unsupported() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, crate::lang::t(
        "Das Dateisystem liefert keine eindeutige Datei-ID.",
        "The file system does not provide a unique file ID.",
    ))
}

fn native(file: &File) -> io::Result<Option<(u64, [u8; 16])>> {
    let mut info: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FileIdInfo, (&mut info as *mut FILE_ID_INFO).cast(), std::mem::size_of_val(&info) as u32) } == 0 {
        let error = io::Error::last_os_error();
        return match error.raw_os_error() {
            Some(1 | 50 | 87) => Ok(None),
            _ => Err(error),
        };
    }
    Ok((info.FileId.Identifier != [0; 16]).then_some((info.VolumeSerialNumber, info.FileId.Identifier)))
}

fn fat_volume(file: &File) -> io::Result<u32> {
    use std::ptr::null_mut;
    let mut name = [0u16; 32];
    let mut volume = 0;
    if unsafe { GetVolumeInformationByHandleW(file.as_raw_handle(), null_mut(), 0, &mut volume, null_mut(), null_mut(), name.as_mut_ptr(), name.len() as u32) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if !name[..6].iter().copied().eq("FAT32\0".encode_utf16()) { return Err(unsupported()); }
    Ok(volume)
}

pub fn journal_id(file: &File) -> io::Result<JournalId> {
    if let Some((volume, id)) = native(file)? { return Ok(JournalId::Native(volume, id)); }
    let volume = fat_volume(file)?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(JournalId::Fat32(volume, info.nFileIndexHigh, info.nFileIndexLow, file.metadata()?.creation_time()))
}

fn first_cluster(file: &File) -> io::Result<i64> {
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::{FSCTL_GET_RETRIEVAL_POINTERS, RETRIEVAL_POINTERS_BUFFER, STARTING_VCN_INPUT_BUFFER};
    let start = STARTING_VCN_INPUT_BUFFER { StartingVcn: 0 };
    let mut data: RETRIEVAL_POINTERS_BUFFER = unsafe { std::mem::zeroed() };
    let mut bytes = 0;
    let ok = unsafe { DeviceIoControl(file.as_raw_handle(), FSCTL_GET_RETRIEVAL_POINTERS,
        (&start as *const STARTING_VCN_INPUT_BUFFER).cast(), std::mem::size_of_val(&start) as u32,
        (&mut data as *mut RETRIEVAL_POINTERS_BUFFER).cast(), std::mem::size_of_val(&data) as u32, &mut bytes, std::ptr::null_mut()) };
    if ok == 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(234) { return Err(e); }
    }
    if bytes < std::mem::size_of_val(&data) as u32 || data.ExtentCount == 0 || data.StartingVcn != 0 || data.Extents[0].Lcn < 0 { return Err(unsupported()); }
    Ok(data.Extents[0].Lcn)
}

fn metadata_hash(meta: &Metadata) -> Sha256 {
    let mut hash = Sha256::new();
    hash.update(meta.file_size().to_le_bytes());
    hash.update(meta.last_write_time().to_le_bytes());
    hash
}

fn empty_id(volume: u32, meta: &Metadata) -> FileId {
    let mut hash = metadata_hash(meta);
    hash.update(meta.creation_time().to_le_bytes());
    FileId::Fat32(volume, hash.finalize().into())
}

fn fingerprint(file: &File, cancelled: &dyn Fn() -> bool) -> io::Result<FileId> {
    let volume = fat_volume(file)?;
    let meta = file.metadata()?;
    if meta.file_size() == 0 { return Ok(empty_id(volume, &meta)); }
    let mut hash = metadata_hash(&meta);
    hash.update(first_cluster(file)?.to_le_bytes());
    let read = hash_contents(file, &mut hash, cancelled)?;
    if read != meta.file_size() { return Err(unsupported()); }
    Ok(FileId::Fat32(volume, hash.finalize().into()))
}

fn hash_contents(mut file: impl Read, hash: &mut Sha256, cancelled: &dyn Fn() -> bool) -> io::Result<u64> {
    let mut buffer = [0; 16384];
    let mut read = 0u64;
    loop {
        if cancelled() { return Err(io::ErrorKind::Interrupted.into()); }
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                hash.update(&buffer[..n]);
                read += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(read)
}

#[derive(Debug, Default)]
pub struct Conflicts {
    duplicates: HashSet<FileId>,
    unreadable: HashSet<std::path::PathBuf>,
}

impl Conflicts {
    pub fn scan<'a>(files: impl Iterator<Item = (&'a Path, FileId)>) -> Self {
        let mut result = Self::default();
        let mut folders = HashMap::new();
        let mut seen = HashSet::new();
        for (dir, id) in files {
            if let FileId::Fat32(volume, _) = id {
                folders.insert(dir, volume);
                if !seen.insert(id) { result.duplicates.insert(id); }
            }
        }
        seen.clear();
        for (dir, volume) in folders {
            let mut scan = || -> io::Result<()> {
                for item in std::fs::read_dir(dir)? {
                    let meta = item?.metadata()?;
                    if meta.is_file() && meta.len() == 0 {
                        let id = empty_id(volume, &meta);
                        if !seen.insert(id) { result.duplicates.insert(id); }
                    }
                }
                Ok(())
            };
            if scan().is_err() { result.unreadable.insert(dir.to_owned()); }
        }
        result
    }

    pub fn contains(&self, dir: &Path, id: FileId) -> bool {
        matches!(id, FileId::Fat32(..)) && (self.duplicates.contains(&id) || self.unreadable.contains(dir))
    }
}

pub fn open(path: &Path, access: u32, expected: Option<FileId>) -> io::Result<(File, FileId)> {
    open_until(path, access, expected, &|| false)
}

pub(crate) fn listing_id(path: &Path, cancelled: &dyn Fn() -> bool) -> io::Result<FileId> {
    if cancelled() { return Err(io::ErrorKind::Interrupted.into()); }
    open_until(path, 0, None, cancelled).map(|(_, id)| id)
}

fn open_until(path: &Path, access: u32, expected: Option<FileId>, cancelled: &dyn Fn() -> bool) -> io::Result<(File, FileId)> {
    let mut options = OpenOptions::new();
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    if !matches!(expected, Some(FileId::Fat32(..))) {
        let file = options.access_mode(access).open(path)?;
        if let Some((volume, id)) = native(&file)? { return Ok((file, FileId::Native(volume, id))); }
        if expected.is_some() { return Err(unsupported()); }
    }
    let file = options.access_mode(access | FILE_GENERIC_READ).share_mode(FILE_SHARE_READ).open(path)?;
    let id = fingerprint(&file, cancelled)?;
    Ok((file, id))
}

pub fn file_id(path: &Path) -> io::Result<FileId> {
    open(path, 0, None).map(|(_, id)| id)
}
