use super::{auth_err, Engine};
use super::support::*;
use super::paths::*;
use super::transfer::{media_info, raw_media_info};
use crate::virtual_tree as vt;
use std::path::{Path, PathBuf};

use grammers_tl_types as tl;

impl Engine {
    pub(crate) fn load_settings(&mut self) {
        let path = self.session_path.parent().map(|p| p.join("settings.json"));
        if let Some(path) = path {
            if let Ok(txt) = std::fs::read_to_string(path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                    self.apply_settings(&v);
                }
            }
        }
    }

    // settings.json eksik/bozuk yazılabilir. Diskten okunan değerler de UI'dan
    // gelenlerle aynı sınırlara çekilir; aksi halde cache_limit_gb=0 önbellek
    // temizliğinde bütün senkronize dosyaları siler (veri kaybı).
    pub(crate) fn apply_settings(&mut self, v: &serde_json::Value) {
        self.cache_limit_gb = clamp_cache_limit_gb(
            v.get("cache_limit_gb").and_then(|x| x.as_u64()).unwrap_or(10));
        self.sync_interval_min = clamp_sync_interval_min(
            v.get("sync_interval_min").and_then(|x| x.as_u64()).unwrap_or(15));
    }

    // Yazma hatası sessizce yutulmaz: arayüz "ayarlar kaydedildi" demeden
    // önce gerçek disk yazımını doğrular.
    pub fn save_settings(&self) -> Result<(), String> {
        let path = self.session_path.parent().map(|p| p.join("settings.json"))
            .ok_or("Ayarlar dizini bulunamadı")?;
        write_json_atomic(&path, &serde_json::json!({
            "cache_limit_gb": self.cache_limit_gb,
            "sync_interval_min": self.sync_interval_min,
        }))
    }

    pub(crate) fn settings_backup_path(&self) -> Option<PathBuf> {
        self.session_path.parent().map(|p| p.join(SETTINGS_BACKUP_FILE))
    }

    // Ayar yedeği yalnızca tercihleri içerir; oturum (session.db) kopyalanmaz.
    // Böylece yedek dosyası Telegram oturum sırrını yanında taşımaz.
    pub fn backup_settings(&self) -> Result<PathBuf, String> {
        let path = self.settings_backup_path().ok_or("Ayarlar dizini bulunamadı")?;
        let data = serde_json::json!({
            "app": "TeleDrive",
            "version": 1,
            "cache_limit_gb": self.cache_limit_gb,
            "sync_interval_min": self.sync_interval_min,
            "saved_at": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),
        });
        write_json_atomic(&path, &data).map_err(|e| format!("Yedek yazılamadı: {}", e))?;
        Ok(path)
    }

    // Bozuk/yabancı bir dosya ayarları sessizce sıfırlamasın: sıkı doğrulama
    // yoksa sıfırlanan cache_limit_gb tüm önbelleği silerek veri kaybettirir.
    pub fn restore_settings(&mut self) -> Result<(u64, u64), String> {
        let path = self.settings_backup_path().ok_or("Ayarlar dizini bulunamadı")?;
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("Yedek okunamadı: {}", e))?;
        let (cache, mins) = parse_settings_backup(&raw)
            .ok_or("Yedek geçersiz veya bozuk; mevcut ayarlar değiştirilmedi")?;
        self.cache_limit_gb = cache;
        self.sync_interval_min = mins;
        self.save_settings()?;
        let _ = self.cleanup_cache();
        Ok((cache, mins))
    }

}
