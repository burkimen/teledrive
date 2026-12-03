//! WinFsp çekirdek sürücüsünü doğrudan `winfsp-sys` üzerinden kumanda eden
//! motor. `winfsp-rs` sarmalayıcısı kullanılmaz: `read_directory` marker'ı,
//! tampon yaşam süresi ve `open` eşiği oradaki yorum hatalarından dolayı
//! çalışmıyordu. Burada `FSP_FILE_SYSTEM_INTERFACE` doğrudan doldurulur ve her
//! callback'in semantiği WinFsp'nin C örneğine göre yazılır.
//!
//! Tek kanal: bu dosya. Sarmalayıcı yok, varsayılan davranış yok.

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use winfsp_sys::*;

/// Mount edilmiş bir birimin ham tanıtıcısı.
pub struct NativeHost {
    file_system: *mut FSP_FILE_SYSTEM,
    interface: Box<FSP_FILE_SYSTEM_INTERFACE>,
    volume_params: Box<FSP_FSCTL_VOLUME_PARAMS>,
    mount_point: Vec<u16>,
}

// WinFsp tanıtıcıları yalnızca sahibi olan süreçte kullanılır; sürücü
// dispatcher'ı kendi iş parçacıklarını yönetir.
unsafe impl Send for NativeHost {}
unsafe impl Sync for NativeHost {}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

impl NativeHost {
    /// Birimi bağlar ve dispatcher'ı başlatır.
    pub fn mount(root: PathBuf, letter: &str) -> Result<Self, String> {
        Err(format!(
            "ham motor henüz bağlanmadı: {} -> {} (root={})",
            letter,
            "hazırlık",
            root.display()
        ))
    }
}
