//! WinFsp DLL'ini bulur. Kurulum yolu kayıt defterinde ve Program Files altında.

use std::path::{Path, PathBuf};

pub fn install_dir() -> Option<PathBuf> {
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(root) = std::env::var(key) {
            let candidate = Path::new(&root).join("WinFsp");
            if candidate.join("bin").exists() {
                return Some(candidate);
            }
        }
    }
    None
}

/// DLL'i sürece yükler. WinFsp, kernel sürücüsüyle konuşabilmek için önce
/// `FspFileSystemCreate` çağrısından önce yüklenmiş olmalı; aksi halde
/// `STATUS_NO_SUCH_DEVICE` (0xC000000E) döner.
pub fn load() -> Result<(), String> {
    winfsp::winfsp_init().map(|_| ()).map_err(|error| format!("WinFsp başlatılamadı: {}", error))
}

/// DLL'in bulunması için `bin` klasörünü arama yoluna ekler.
pub fn prepare() -> Result<(), String> {
    let dir = install_dir().ok_or("WinFsp kurulu değil")?;
    let bin = dir.join("bin");
    let current = std::env::var("PATH").unwrap_or_default();
    let bin_text = bin.to_string_lossy().to_string();
    if !current.split(';').any(|part| part.eq_ignore_ascii_case(&bin_text)) {
        std::env::set_var("PATH", format!("{};{}", bin_text, current));
    }
    Ok(())
}
