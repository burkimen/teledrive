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

    fn relative(&self, path: &std::path::Path) -> String {
        path.strip_prefix(&self.root)
            .map(|rest| rest.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    }

    /// Yerelde ya da Telegram indexinde bulunuyor mu?
    pub fn exists(&self, path: &std::path::Path) -> bool {
        if path.exists() { return true; }
        let name = self.relative(path);
        self.remote.lock()
            .map(|remote| {
                remote.iter().any(|file| file.path == name)
                    || (!name.is_empty()
                        && remote.iter().any(|file| file.path.starts_with(&format!("{}/", name))))
            })
            .unwrap_or(false)
    }

    /// Yerelde yoksa Telegram'dan indirir. `read` senkron olduğu için bloklar.
    pub fn ensure_local(&self, path: &std::path::Path) -> Result<(), crate::native::wide::STATUS> {
        use crate::native::wide::*;
        if path.exists() { return Ok(()); }
        let name = self.relative(path);
        let id = {
            let remote = self.remote.lock().map_err(|_| STATUS_ACCESS_DENIED)?;
            remote.iter().find(|file| file.path == name).map(|file| file.id)
        };
        let Some(id) = id else { return Err(STATUS_OBJECT_NAME_NOT_FOUND); };
        let endpoint = self.gateway.lock().map_err(|_| STATUS_ACCESS_DENIED)?.clone();
        let Some((port, token)) = endpoint else { return Err(STATUS_ACCESS_DENIED); };
        let body = serde_json::json!({ "id": id, "name": name });
        let answer = ureq::post(&format!("http://127.0.0.1:{}/download", port))
            .set("x-teledrive-token", &token)
            .timeout(std::time::Duration::from_secs(180))
            .send_json(body);
        match answer {
            Ok(_) if path.exists() => Ok(()),
            _ => Err(STATUS_IO_DEVICE_ERROR),
        }
    }

    /// Yerel dosyalar + sanal klasörlerin ilk bileşeni, sıralı ve tekil.
    pub fn visible_names(&self, directory: &std::path::Path) -> Vec<String> {
        let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        if let Ok(entries) = std::fs::read_dir(directory) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                // Uygulamanın kendi indeks dosyaları sanal sürücüde görünmez;
                // 89 gerçek dosya + 2 dahili dosya = 91 değil, 89 satır.
                // Uygulamanın kendi dosyaları sürücüde görünmez: indeks ve
                // yarım kalmış transfer parçaları (.tdpart) kullanıcıya ait değil.
                if name.starts_with(".teledrive") || name.ends_with(".tdpart") {
                    continue;
                }
                names.insert(name);
            }
        }
        let prefix = self.relative(directory);
        if let Ok(remote) = self.remote.lock() {
            for file in remote.iter() {
                let rest = if prefix.is_empty() {
                    file.path.as_str()
                } else {
                    match file.path.strip_prefix(&format!("{}/", prefix)) { Some(rest) => rest, None => continue }
                };
                if let Some(head) = rest.split('/').next() {
                    if head.is_empty() || head.starts_with("_teledrive_selftest") {
                        continue;
                    }
                    names.insert(head.to_string());
                }
            }
        }
        names.into_iter().collect()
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
