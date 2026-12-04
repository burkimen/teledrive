//! Güncelleme durumunun tek kaynağı. Arayüz bunu yoklar, motor günceller.

use std::sync::{Mutex, OnceLock};

#[derive(Clone, Default, serde::Serialize)]
pub struct UpdateStatus {
    /// Çalışan sürüm.
    pub current: String,
    /// GitHub'daki en son sürüm (varsa).
    pub latest: String,
    /// Paket indi ve doğrulandı mı.
    pub ready: bool,
    /// İndirme sürüyor mu.
    pub downloading: bool,
    /// İndirilen bayt.
    pub progress: u64,
    /// Toplam bayt.
    pub total: u64,
    /// Son hata; boşsa sorun yok.
    pub error: String,
    /// Son kontrolün unix zamanı.
    pub checked_at: u64,
    /// Hazır paketin yolu.
    pub setup: String,
}

fn slot() -> &'static Mutex<UpdateStatus> {
    static SLOT: OnceLock<Mutex<UpdateStatus>> = OnceLock::new();
    SLOT.get_or_init(|| {
        Mutex::new(UpdateStatus {
            current: super::current_version(),
            ..Default::default()
        })
    })
}

/// Kilit zehirlenirse panik yerine varsayılana döner: arayüz asla kilitlenmez.
fn lock() -> std::sync::MutexGuard<'static, UpdateStatus> {
    match slot().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn snapshot() -> UpdateStatus {
    lock().clone()
}

pub fn set_latest(version: &str, setup: &str, total: u64) {
    let mut state = lock();
    state.latest = version.to_string();
    state.setup = setup.to_string();
    state.total = total;
    state.checked_at = now();
    state.error.clear();
}

pub fn set_downloading(active: bool) {
    lock().downloading = active;
}

pub fn set_progress(progress: u64) {
    lock().progress = progress;
}

pub fn set_ready(path: &str, total: u64) {
    let mut state = lock();
    state.ready = true;
    state.downloading = false;
    state.progress = total;
    state.total = total;
    state.setup = path.to_string();
    state.error.clear();
}

pub fn set_error(message: &str) {
    let mut state = lock();
    state.downloading = false;
    state.error = message.to_string();
    state.checked_at = now();
}

/// Yeni sürüm yok: bayat "hazır" bilgisi temizlenir.
pub fn clear_available() {
    let mut state = lock();
    state.latest.clear();
    state.ready = false;
    state.downloading = false;
    state.progress = 0;
    state.total = 0;
    state.setup.clear();
    state.checked_at = now();
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
