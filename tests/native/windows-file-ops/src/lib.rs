//! Win32 boundary for disposable transaction fixtures only.
//! The application and its production core do not depend on this crate.
#![cfg(windows)]
#![deny(unsafe_code)]

use std::{
    fs::{self, File},
    io,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ID_INFO, FileIdInfo, GetDiskFreeSpaceExW, GetFileInformationByHandleEx, ReplaceFileW,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIdentity {
    volume: u64,
    id: [u8; 16],
}

impl FileIdentity {
    /// Lossless components for the disposable catalogue's cross-process record.
    pub fn parts(self) -> (u64, [u8; 16]) {
        (self.volume, self.id)
    }
}

/// Capture identity without retaining a handle that would block exclusive replacement.
#[allow(unsafe_code)]
pub fn file_identity(file: &File) -> io::Result<FileIdentity> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: the borrowed File keeps the HANDLE live, and the writable buffer is
    // initialized and exactly the size of the FILE_ID_INFO requested from Win32.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut info as *mut FILE_ID_INFO).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(FileIdentity {
        volume: info.VolumeSerialNumber,
        id: info.FileId.Identifier,
    })
}

fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"));
    }
    wide.push(0);
    Ok(wide)
}

/// A single same-directory native replacement, with an explicit vacant displacement name.
/// Only a fixture owner with an independently flushed/verified backup may call this.
/// No ignore-ACL/merge flags, no unsupported WRITE_THROUGH flag, and no rename fallback.
/// Failure is not a statement about which names still exist.
#[allow(unsafe_code)]
pub fn replace_file(replaced: &Path, replacement: &Path, displaced: &Path) -> io::Result<()> {
    if !replaced.is_absolute()
        || replaced.parent() != replacement.parent()
        || replaced.parent() != displaced.parent()
        || replaced == replacement
        || replaced == displaced
        || replacement == displaced
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not distinct same-directory paths",
        ));
    }
    match fs::symlink_metadata(displaced) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "displacement exists",
            ));
        }
    }
    let target = wide_path(replaced)?;
    let incoming = wide_path(replacement)?;
    let backup = wide_path(displaced)?;
    // SAFETY: each buffer is NUL-terminated UTF-16, alive for the call; optional
    // reserved pointers are null. The caller must re-inspect disk even on failure.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            incoming.as_ptr(),
            backup.as_ptr(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Free bytes available to the calling account on the fixture's volume.
/// This is a snapshot, not a reservation or a guarantee that a write will succeed.
#[allow(unsafe_code)]
pub fn available_bytes(directory: &Path) -> io::Result<u64> {
    let path = wide_path(directory)?;
    let mut available = 0u64;
    // SAFETY: the NUL-terminated path and writable u64 live through the call;
    // the two unused optional outputs are explicitly null.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(available)
}
