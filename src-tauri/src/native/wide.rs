//! UTF-16 ve NTSTATUS yardımcıları. WinFsp C API'si geniş karakter kullanır.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

/// NTSTATUS değeri (WinFsp callback'lerinin dönüş tipi).
pub type STATUS = i32;
/// `STATUS_SUCCESS`
pub const STATUS_SUCCESS: i32 = 0;
pub const STATUS_OBJECT_NAME_NOT_FOUND: i32 = 0xC000_0034u32 as i32;
pub const STATUS_ACCESS_DENIED: i32 = 0xC000_0022u32 as i32;
pub const STATUS_INVALID_DEVICE_REQUEST: i32 = 0xC000_0010u32 as i32;
pub const STATUS_OBJECT_NAME_COLLISION: i32 = 0xC000_0035u32 as i32;
pub const STATUS_IO_DEVICE_ERROR: i32 = 0xC000_0185u32 as i32;
pub const STATUS_NOT_A_DIRECTORY: i32 = 0xC000_010Du32 as i32;

/// Null ile biten UTF-16 tamponu.
pub fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

/// Sabit genişlikli WinFsp alanına (ör. `[WCHAR; 16]`) yazı kopyalar.
pub fn copy_into(field: &mut [u16], text: &str) {
    let encoded: Vec<u16> = text.encode_utf16().collect();
    let limit = field.len().saturating_sub(1);
    let count = encoded.len().min(limit);
    field[..count].copy_from_slice(&encoded[..count]);
    field[count] = 0;
}

/// WinFsp'den gelen `PWSTR` adresi Rust yoluna çevrilir.
pub fn path_from_ptr(root: &Path, pointer: *const u16) -> Option<std::path::PathBuf> {
    if pointer.is_null() {
        return None;
    }
    let mut length = 0usize;
    unsafe {
        while *pointer.add(length) != 0 && length < 32_767 {
            length += 1;
        }
        let slice = std::slice::from_raw_parts(pointer, length);
        let text = String::from_utf16_lossy(slice);
        let trimmed = text.trim_start_matches(['\\', '/']);
        if trimmed.is_empty() {
            return Some(root.to_path_buf());
        }
        let relative = Path::new(trimmed);
        for component in relative.components() {
            match component {
                std::path::Component::Normal(_) | std::path::Component::CurDir => {}
                _ => return None,
            }
        }
        Some(root.join(relative))
    }
}
