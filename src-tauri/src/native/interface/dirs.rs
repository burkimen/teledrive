//! Dizin listeleme. WinFsp'nin `FspFileSystemReadDirectoryBuffer` yardımcısı
//! kullanılmaz; girişler `FSP_FSCTL_DIR_INFO` olarak doğrudan tampona yazılır.
//! `read_directory` bu yüzden her çağrıda marker'dan sonrasını üretir.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use winfsp_sys::*;

use crate::native::interface::file::{fill, FILE_ATTRIBUTE_DIRECTORY};
use crate::native::state;
use crate::native::wide::{path_from_ptr, STATUS_ACCESS_DENIED, STATUS_SUCCESS};

fn name_of(pointer: PWSTR) -> Vec<u16> {
    if pointer.is_null() {
        return Vec::new();
    }
    let mut length = 0usize;
    unsafe {
        while *pointer.add(length) != 0 && length < 4096 {
            length += 1;
        }
        std::slice::from_raw_parts(pointer, length).to_vec()
    }
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Dizin girişini tampona yazar. Sığmazsa `false`.
unsafe fn write_entry(buffer: *mut u8, cursor: &mut usize, capacity: usize, name: &str, info: &FSP_FSCTL_FILE_INFO) -> bool {
    let name_units: Vec<u16> = OsStr::new(name).encode_wide().collect();
    let base = std::mem::offset_of!(FSP_FSCTL_DIR_INFO, FileNameBuf);
    let size = base + (name_units.len() + 1) * 2;
    if *cursor + size > capacity {
        return false;
    }
    let entry = buffer.add(*cursor);
    std::ptr::write_bytes(entry, 0, size);
    *(entry as *mut u16) = size as u16;
    let info_offset = std::mem::offset_of!(FSP_FSCTL_DIR_INFO, FileInfo);
    std::ptr::copy_nonoverlapping(
        info as *const FSP_FSCTL_FILE_INFO as *const u8,
        entry.add(info_offset),
        std::mem::size_of::<FSP_FSCTL_FILE_INFO>(),
    );
    std::ptr::copy_nonoverlapping(
        name_units.as_ptr(),
        entry.add(base) as *mut u16,
        name_units.len(),
    );
    *cursor += size;
    true
}

pub unsafe extern "C" fn read_directory(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    _pattern: PWSTR,
    marker: PWSTR,
    buffer: PVOID,
    length: ULONG,
    bytes_transferred: PULONG,
) -> NTSTATUS {
    eprintln!("[td] read_directory");
    if file_context.is_null() || buffer.is_null() || bytes_transferred.is_null() {
        return STATUS_ACCESS_DENIED;
    }
    let Some(current) = state::current() else {
        return STATUS_ACCESS_DENIED;
    };
    let directory = &*(file_context as *const std::path::PathBuf);

    let mut names: Vec<String> = vec![".".to_string(), "..".to_string()];
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            names.push(entry.file_name().to_string_lossy().to_string());
        }
    }
    let mut files = names.split_off(2);
    files.sort();
    files.dedup();
    names.extend(files);

    // Marker, Windows'un "buradan devam et" işaretidir.
    let wanted = text(&name_of(marker));
    let start = if wanted.is_empty() {
        0
    } else {
        names.iter().position(|name| *name == wanted).map(|index| index + 1).unwrap_or(0)
    };

    let mut cursor = 0usize;
    for name in &names[start..] {
        let mut info: FSP_FSCTL_FILE_INFO = std::mem::zeroed();
        if name == "." || name == ".." {
            info.FileAttributes = FILE_ATTRIBUTE_DIRECTORY;
        } else {
            fill(&directory.join(name), &mut info);
        }
        if !write_entry(buffer as *mut u8, &mut cursor, length as usize, name, &info) {
            break;
        }
    }
    *bytes_transferred = cursor as ULONG;
    STATUS_SUCCESS
}

pub unsafe extern "C" fn get_dir_info_by_name(
    _file_system: *mut FSP_FILE_SYSTEM,
    file_context: PVOID,
    file_name: PWSTR,
    dir_info: *mut FSP_FSCTL_DIR_INFO,
) -> NTSTATUS {
    if file_context.is_null() || dir_info.is_null() {
        return STATUS_ACCESS_DENIED;
    }
    let Some(current) = state::current() else {
        return STATUS_ACCESS_DENIED;
    };
    let directory = &*(file_context as *const std::path::PathBuf);
    let name = text(&name_of(file_name));
    let target = path_from_ptr(&current.root, file_name).unwrap_or_else(|| directory.join(&name));
    let mut info: FSP_FSCTL_FILE_INFO = std::mem::zeroed();
    fill(&target, &mut info);
    (*dir_info).Size = std::mem::offset_of!(FSP_FSCTL_DIR_INFO, FileNameBuf) as u16;
    (*dir_info).FileInfo = info;
    STATUS_SUCCESS
}
