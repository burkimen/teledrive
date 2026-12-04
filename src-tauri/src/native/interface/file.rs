//! Okuma yolu: güvenlik sorgusu, açma, boyut, okuma, kapatma.
//!
//! `FileContext` olarak `Box<PathBuf>` taşınır; `close` bunu geri alır. Böylece
//! her tanıtıcı kendi yolunu bilir ve indirme gerekip gerekmediğine karar verir.

use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use winfsp_sys::*;

use crate::native::state;
use crate::native::wide::{path_from_ptr, STATUS_ACCESS_DENIED, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS};

/// Dosya özniteliği: arşiv. Dizin için `FILE_ATTRIBUTE_DIRECTORY`.
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
pub const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x80;

/// Yerel dosya ya da sanal ağaç kaydından boyut/öznitelik doldurur.
pub fn fill(path: &std::path::Path, info: &mut FSP_FSCTL_FILE_INFO) {
    if let Ok(metadata) = std::fs::metadata(path) {
        info.FileAttributes = if metadata.is_dir() {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_ARCHIVE
        };
        info.FileSize = metadata.len();
        info.AllocationSize = (metadata.len() + 4095) / 4096 * 4096;
        return;
    }
    let Some(current) = state::current() else {
        info.FileAttributes = 0;
        return;
    };
    if let Some(size) = current.remote_size(path) {
        info.FileAttributes = FILE_ATTRIBUTE_ARCHIVE;
        info.FileSize = size;
        info.AllocationSize = (size + 4095) / 4096 * 4096;
    } else if current.is_remote_directory(path) {
        info.FileAttributes = FILE_ATTRIBUTE_DIRECTORY;
    } else {
        info.FileAttributes = 0;
    }
}

/// Dosya yoksa yerelde oluşturur (Windows kaydetme akışı).
pub unsafe fn ensure_open(path: &std::path::Path) -> bool {
    if path.exists() { return true; }
    let is_dir = false;
    if let Some(parent) = path.parent() {
        if !parent.exists() { return false; }
    }
    if is_dir { std::fs::create_dir_all(path).is_ok() }
    else { std::fs::File::create(path).is_ok() }
}

pub unsafe extern "C" fn get_security_by_name(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_name: PWSTR,
    file_attributes: PUINT32,
    _security_descriptor: PSECURITY_DESCRIPTOR,
    security_descriptor_size: *mut SIZE_T,
) -> NTSTATUS {
    let Some(current) = state::current() else {
        return STATUS_ACCESS_DENIED;
    };
    let Some(path) = path_from_ptr(&current.root, file_name) else {
        return STATUS_ACCESS_DENIED;
    };
    let mut info: FSP_FSCTL_FILE_INFO = std::mem::zeroed();
    fill(&path, &mut info);
    if info.FileAttributes == 0 {
        return STATUS_OBJECT_NAME_NOT_FOUND;
    }
    if !file_attributes.is_null() {
        *file_attributes = info.FileAttributes;
    }
    if !security_descriptor_size.is_null() {
        *security_descriptor_size = 0;
    }
    STATUS_SUCCESS
}

pub unsafe extern "C" fn open(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_name: PWSTR,
    _create_options: UINT32,
    _granted_access: UINT32,
    file_context: *mut PVOID,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(current) = state::current() else {
        return STATUS_ACCESS_DENIED;
    };
    let Some(path) = path_from_ptr(&current.root, file_name) else {
        return STATUS_ACCESS_DENIED;
    };
    // Telegram'da duran dosya açılmadan önce indirilir; Windows kaydetme
    // akışında dosya yoksa yerelde oluşturulur.
    if !path.exists() { let _ = current.ensure_local(&path); }
    if !path.exists() && !current.is_remote_directory(&path) && !ensure_open(&path) {
        return STATUS_OBJECT_NAME_NOT_FOUND;
    }
    let mut info: FSP_FSCTL_FILE_INFO = std::mem::zeroed();
    fill(&path, &mut info);
    if info.FileAttributes == 0 {
        return STATUS_OBJECT_NAME_NOT_FOUND;
    }
    if !file_info.is_null() {
        *file_info = info;
    }
    if !file_context.is_null() {
        *file_context = Box::into_raw(Box::new(path)) as PVOID;
    }
    STATUS_SUCCESS
}

pub unsafe extern "C" fn get_file_info(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    if file_context.is_null() || file_info.is_null() {
        return STATUS_ACCESS_DENIED;
    }
    let path = &*(file_context as *const PathBuf);
    fill(path, &mut *file_info);
    STATUS_SUCCESS
}

pub unsafe extern "C" fn read(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    buffer: PVOID,
    offset: UINT64,
    length: ULONG,
    bytes_transferred: PULONG,
) -> NTSTATUS {
    if file_context.is_null() || buffer.is_null() || bytes_transferred.is_null() {
        return STATUS_ACCESS_DENIED;
    }
    let path = &*(file_context as *const PathBuf);
    if let Some(current) = state::current() {
        if !path.exists() { let _ = current.ensure_local(path); }
    }
    if let Ok(mut file) = std::fs::File::open(path) {
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return STATUS_ACCESS_DENIED;
        }
        let slice = std::slice::from_raw_parts_mut(buffer as *mut u8, length as usize);
        match file.read(slice) {
            Ok(read_bytes) => {
                *bytes_transferred = read_bytes as ULONG;
                return STATUS_SUCCESS;
            }
            Err(_) => return STATUS_ACCESS_DENIED,
        }
    }
    // Yerelde yok: talep üzerine indirme buraya bağlanacak.
    *bytes_transferred = 0;
    STATUS_SUCCESS
}

pub unsafe extern "C" fn close(_file_system: *mut FSP_FILE_SYSTEM, file_context: PVOID) {
    if file_context.is_null() {
        return;
    }
    drop(Box::from_raw(file_context as *mut PathBuf));
}

/// Kullanılmayan C tiplerini sessizleştirir.
type _Unused = c_void;
