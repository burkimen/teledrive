//! Callback'lerin paylaştığı durum.
//!
//! WinFsp `UserContext` taşıyıcısı bu bağlamada yok; süreç başına tek bir
//! sürücü çalıştığı için durum global tutulur.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::virtual_tree::TreeFile;

/// Sürücünün gördüğü her şey buradan beslenir.
pub struct FsState {
    /// Yerel eşleme klasörü (önbellek).
    pub root: PathBuf,
    /// Telegram'daki dosyalar; yerelde olmayanlar da listelenir.
    pub remote: Arc<Mutex<Vec<TreeFile>>>,
    /// Talep üzerine indirme için gateway adresi.
    pub gateway: Arc<Mutex<Option<(u16, String)>>>,
    /// `set_delete` ile işaretlenip `cleanup`'ta silinecek yollar.
    pub pending_delete: Mutex<HashSet<PathBuf>>,
}

impl FsState {
    pub fn new(
        root: PathBuf,
        remote: Arc<Mutex<Vec<TreeFile>>>,
        gateway: Arc<Mutex<Option<(u16, String)>>>,
    ) -> Self {
        Self { root, remote, gateway, pending_delete: Mutex::new(HashSet::new()) }
    }

    /// Yerelde yoksa Telegram'daki yolu döndürür.
    pub fn remote_size(&self, path: &std::path::Path) -> Option<u64> {
        let relative = path.strip_prefix(&self.root).ok()?;
        let name = relative.to_string_lossy().replace('\\', "/");
        let remote = self.remote.lock().ok()?;
        remote.iter().find(|file| file.path == name).map(|file| file.size)
    }

    /// Altında dosya bulunan bir yol klasördür.
    pub fn is_remote_directory(&self, path: &std::path::Path) -> bool {
        let relative = match path.strip_prefix(&self.root) {
            Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
            Err(_) => return false,
        };
        if relative.is_empty() {
            return true;
        }
        let prefix = format!("{}/", relative);
        self.remote
            .lock()
            .map(|remote| remote.iter().any(|file| file.path.starts_with(&prefix)))
            .unwrap_or(false)
    }
}

static CURRENT: Mutex<Option<Arc<FsState>>> = Mutex::new(None);

/// Sürücü bağlanırken çağrılır; önceki durum varsa onun yerine geçer.
pub fn install(state: Arc<FsState>) {
    if let Ok(mut slot) = CURRENT.lock() {
        *slot = Some(state);
    }
}

/// Bağlı sürücünün durumu. Kaldırıldıysa `None`.
pub fn current() -> Option<Arc<FsState>> {
    CURRENT.lock().ok().and_then(|slot| slot.clone())
}
