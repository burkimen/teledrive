//! Dizin listeleme. WinFsp'nin DirBuffer yardımcıları kullanılır: girişler
//! 8 bayt hizalanır ve tampon bir sıfır boyutlu EOF girişiyle biter. Elle
//! arka arkaya yazılan ham girişler Windows tarafından okunmuyordu.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::Mutex;

use winfsp_sys::*;

use crate::native::interface::file::{fill, FILE_ATTRIBUTE_DIRECTORY};
use crate::native::state;
use crate::native::wide::{
    path_from_ptr, STATUS_ACCESS_DENIED, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_SUCCESS,
};

/// Ham işaretçi `Mutex` içinde taşınamaz; WinFsp tamponu büyütürken adresi
/// değiştirdiği için sabit bir bellek konumu gerekir.
struct DirBufferSlot(PVOID);
unsafe impl Send for DirBufferSlot {}
static DIR_BUFFER: Mutex<DirBufferSlot> = Mutex::new(DirBufferSlot(std::ptr::null_mut()));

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

/// Tek girişi WinFsp tamponuna ekler. `FspFileSystemFillDirectoryBuffer`
/// çağrısı arasında kilitli olmalı; hizalamayı ve boyutu WinFsp yapar.
unsafe fn add_entry(slot: &mut PVOID, directory: &std::path::Path, name: &str) -> Result<(), NTSTATUS> {
    let mut info: FSP_FSCTL_FILE_INFO = std::mem::zeroed();
    if name == "." || name == ".." {
        info.FileAttributes = FILE_ATTRIBUTE_DIRECTORY;
    } else {
        fill(&directory.join(name), &mut info);
    }
    let units: Vec<u16> = OsStr::new(name).encode_wide().chain(std::iter::once(0)).collect();
    let base = std::mem::offset_of!(FSP_FSCTL_DIR_INFO, FileNameBuf);
    let size = base + units.len() * 2;
    let mut words = vec![0u64; size.div_ceil(8)];
    let entry = words.as_mut_ptr() as *mut FSP_FSCTL_DIR_INFO;
    (*entry).Size = size as u16;
    (*entry).FileInfo = info;
    std::ptr::copy_nonoverlapping(units.as_ptr(), (words.as_mut_ptr() as *mut u8).add(base) as *mut u16, units.len());
    let mut status: NTSTATUS = STATUS_SUCCESS;
    if FspFileSystemFillDirectoryBuffer(slot, entry, &mut status) == 0 {
        return Err(status);
    }
    Ok(())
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
    if file_context.is_null() || buffer.is_null() || bytes_transferred.is_null() {
        return STATUS_ACCESS_DENIED;
    }
    let Some(current) = state::current() else {
        return STATUS_ACCESS_DENIED;
    };
    let directory = &*(file_context as *const std::path::PathBuf);

    let mut names: Vec<String> = vec![".".to_string(), "..".to_string()];
    names.extend(current.visible_names(directory));

    // Marker, Windows'un "buradan devam et" işaretidir.
    let wanted = text(&name_of(marker));
    let start = if wanted.is_empty() {
        0
    } else {
        names.iter().position(|name| *name == wanted).map(|index| index + 1).unwrap_or(0)
    };

    let mut guard = match DIR_BUFFER.lock() {
        Ok(guard) => guard,
        Err(_) => return STATUS_ACCESS_DENIED,
    };
    let mut status: NTSTATUS = STATUS_SUCCESS;
    if FspFileSystemAcquireDirectoryBufferEx(&mut guard.0, 1, 0, &mut status) == 0 {
        return status;
    }
    for name in &names[start..] {
        if let Err(code) = add_entry(&mut guard.0, directory, name) {
            FspFileSystemReleaseDirectoryBuffer(&mut guard.0);
            return code;
        }
    }
    FspFileSystemReleaseDirectoryBuffer(&mut guard.0);

    // Listeyi marker'a göre kendimiz kestiğimizden tamponu baştan okutuyoruz.
    // ReadDirectoryBuffer sonuna EOF girişini (Size=0) kendisi yazıyor.
    FspFileSystemReadDirectoryBuffer(
        &mut guard.0,
        std::ptr::null_mut(),
        buffer,
        length,
        bytes_transferred,
    );
    drop(guard);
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
    if info.FileAttributes == 0 { return STATUS_OBJECT_NAME_NOT_FOUND; }
    let units: Vec<u16> = OsStr::new(&name).encode_wide().collect();
    let base = std::mem::offset_of!(FSP_FSCTL_DIR_INFO, FileNameBuf);
    let size = base + (units.len() + 1) * 2;
    std::ptr::write_bytes(dir_info as *mut u8, 0, size);
    (*dir_info).Size = size as u16;
    (*dir_info).FileInfo = info;
    std::ptr::copy_nonoverlapping(units.as_ptr(), (dir_info as *mut u8).add(base) as *mut u16, units.len());
    STATUS_SUCCESS
}
