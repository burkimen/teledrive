//! Callback'lerin paylaştığı durum. WinFsp `UserContext` olarak taşınır.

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
}
