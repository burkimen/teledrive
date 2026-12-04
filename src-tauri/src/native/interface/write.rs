//! Yazma yolu. WinFsp bu callback'leri olmadan her işlemi
//! STATUS_INVALID_DEVICE_REQUEST (0xC0000010) ile reddeder.
//! `FileContext` her tanıtıcı için `Box<PathBuf>`; `close` geri alır.

use std::io::{Seek, SeekFrom, Write as _};
use std::path::PathBuf;

use winfsp_sys::*;

use crate::native::interface::file::fill;
use crate::native::state;
use crate::native::wide::{
    path_from_ptr, STATUS_ACCESS_DENIED, STATUS_OBJECT_NAME_COLLISION, STATUS_SUCCESS,
};

fn context_path(context: PVOID) -> Option<&'static PathBuf> {
    if context.is_null() { None } else { Some(unsafe { &*(context as *const PathBuf) }) }
}

unsafe fn refresh(path: &std::path::Path, info: *mut FSP_FSCTL_FILE_INFO) {
    if !info.is_null() { fill(path, &mut *info); }
}

/// Dosya ya da klasör oluşturur; bilgi ve dosya bağlamını doldurur.
pub unsafe extern "C" fn create(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_name: PWSTR,
    create_options: UINT32,
    _granted_access: UINT32,
    _file_attributes: UINT32,
    _security_descriptor: PSECURITY_DESCRIPTOR,
    _allocation_size: UINT64,
    file_context: *mut PVOID,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(current) = state::current() else { return STATUS_ACCESS_DENIED; };
    let Some(path) = path_from_ptr(&current.root, file_name) else { return STATUS_ACCESS_DENIED; };
    const FILE_DIRECTORY_FILE: UINT32 = 0x1;
    if path.exists() { return STATUS_OBJECT_NAME_COLLISION; }
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    let made = if create_options & FILE_DIRECTORY_FILE != 0 {
        std::fs::create_dir_all(&path)
    } else {
        std::fs::File::create(&path).map(|_| ())
    };
    if made.is_err() { return STATUS_ACCESS_DENIED; }
    refresh(&path, file_info);
    if !file_context.is_null() { *file_context = Box::into_raw(Box::new(path)) as PVOID; }
    STATUS_SUCCESS
}

/// Var olan dosyayı sıfırlar (FILE_OVERWRITE).
pub unsafe extern "C" fn overwrite(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_attributes: UINT32,
    _replace_file_attributes: BOOLEAN,
    allocation_size: UINT64,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(path) = context_path(file_context) else { return STATUS_ACCESS_DENIED; };
    let handle = std::fs::OpenOptions::new().write(true).truncate(true).open(path)
        .map_err(|_| STATUS_ACCESS_DENIED);
    let Ok(handle) = handle else { return STATUS_ACCESS_DENIED; };
    if allocation_size > 0 { let _ = handle.set_len(allocation_size); }
    drop(handle);
    refresh(path, file_info);
    STATUS_SUCCESS
}

pub unsafe extern "C" fn write(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    buffer: PVOID,
    offset: UINT64,
    length: ULONG,
    _write_to_end_of_file: BOOLEAN,
    _constrained_io: BOOLEAN,
    bytes_transferred: PULONG,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let (Some(path), Some(count)) = (context_path(file_context), bytes_transferred.as_mut()) else {
        return STATUS_ACCESS_DENIED;
    };
    *count = 0;
    if buffer.is_null() { return STATUS_ACCESS_DENIED; }
    let data = std::slice::from_raw_parts(buffer as *const u8, length as usize);
    let mut handle = match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(handle) => handle,
        Err(_) => return STATUS_ACCESS_DENIED,
    };
    if handle.seek(SeekFrom::Start(offset)).is_err() { return STATUS_ACCESS_DENIED; }
    if handle.write_all(data).is_err() || handle.flush().is_err() { return STATUS_ACCESS_DENIED; }
    drop(handle);
    *count = length;
    refresh(path, file_info);
    STATUS_SUCCESS
}

pub unsafe extern "C" fn flush(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(path) = context_path(file_context) else { return STATUS_SUCCESS; };
    if let Ok(handle) = std::fs::OpenOptions::new().write(true).open(path) { let _ = handle.sync_all(); }
    refresh(path, file_info);
    STATUS_SUCCESS
}

pub unsafe extern "C" fn set_file_size(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    new_size: UINT64,
    _set_allocation_size: BOOLEAN,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(path) = context_path(file_context) else { return STATUS_ACCESS_DENIED; };
    let handle = std::fs::OpenOptions::new().write(true).open(path);
    let Ok(handle) = handle else { return STATUS_ACCESS_DENIED; };
    if handle.set_len(new_size).is_err() { return STATUS_ACCESS_DENIED; }
    drop(handle);
    refresh(path, file_info);
    STATUS_SUCCESS
}

pub unsafe extern "C" fn set_basic_info(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_attributes: UINT32,
    _creation_time: UINT64,
    _last_access_time: UINT64,
    _last_write_time: UINT64,
    _last_change_time: UINT64,
    file_info: *mut FSP_FSCTL_FILE_INFO,
) -> NTSTATUS {
    let Some(path) = context_path(file_context) else { return STATUS_ACCESS_DENIED; };
    refresh(path, file_info);
    STATUS_SUCCESS
}

/// Silme isteği işaretlenir; gerçek silme `cleanup` sırasında yapılır.
pub unsafe extern "C" fn set_delete(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_name: PWSTR,
    delete_file: BOOLEAN,
) -> NTSTATUS {
    let Some(path) = context_path(file_context) else { return STATUS_ACCESS_DENIED; };
    let Some(current) = state::current() else { return STATUS_ACCESS_DENIED; };
    if let Ok(mut marked) = current.pending_delete.lock() {
        if delete_file != 0 { marked.insert(path.clone()); } else { marked.remove(path); }
    }
    STATUS_SUCCESS
}

pub unsafe extern "C" fn can_delete(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_name: PWSTR,
) -> NTSTATUS {
    if context_path(file_context).is_none() { STATUS_ACCESS_DENIED } else { STATUS_SUCCESS }
}

pub unsafe extern "C" fn rename(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_name: PWSTR,
    new_file_name: PWSTR,
    replace_if_exists: BOOLEAN,
) -> NTSTATUS {
    let (Some(path), Some(current)) = (context_path(file_context), state::current()) else {
        return STATUS_ACCESS_DENIED;
    };
    let Some(target) = path_from_ptr(&current.root, new_file_name) else { return STATUS_ACCESS_DENIED; };
    if target.exists() && replace_if_exists == 0 { return STATUS_OBJECT_NAME_COLLISION; }
    if let Some(parent) = target.parent() { let _ = std::fs::create_dir_all(parent); }
    if std::fs::rename(path, &target).is_err() { return STATUS_ACCESS_DENIED; }
    STATUS_SUCCESS
}

/// Tanıtıcı kapanırken bekleyen silmeyi uygular.
pub unsafe extern "C" fn cleanup(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _file_name: PWSTR,
    flags: ULONG,
) {
    let (Some(path), Some(current)) = (context_path(file_context), state::current()) else { return; };
    let marked = current.pending_delete.lock().map(|mut set| set.remove(path)).unwrap_or(false);
    if flags & 0x4 != 0 || marked {
        if path.is_dir() { let _ = std::fs::remove_dir(path); }
        else { let _ = std::fs::remove_file(path); }
    }
}

