//! Manifest, settings persistence and numeric limits.
//! No engine state, no I/O beyond the local folder.

use std::collections::HashMap;
use std::path::Path;

pub(crate) const INDEX_FILE: &str = ".teledrive_index.json";
pub(crate) const INDEX_BACKUP: &str = ".teledrive_index.json.bak";
pub(crate) const SETTINGS_BACKUP_FILE: &str = "teleDrive-settings-backup.json";
pub(crate) const FAILURES_FILE: &str = "failures.json";
pub(crate) const REMOTE_INDEX_FILE: &str = "remote-index.json";

pub(crate) const CACHE_LIMIT_MIN_GB: u64 = 1;
pub(crate) const CACHE_LIMIT_MAX_GB: u64 = 200;
pub(crate) const SYNC_INTERVAL_MIN_MIN: u64 = 1;
pub(crate) const SYNC_INTERVAL_MAX_MIN: u64 = 1440;

pub(crate) fn clamp_cache_limit_gb(value: u64) -> u64 {
    value.clamp(CACHE_LIMIT_MIN_GB, CACHE_LIMIT_MAX_GB)
}

pub(crate) fn clamp_sync_interval_min(value: u64) -> u64 {
    value.clamp(SYNC_INTERVAL_MIN_MIN, SYNC_INTERVAL_MAX_MIN)
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub(crate) struct SyncEntry { pub(crate) size: u64, pub(crate) mtime_ms: u64 }

/// Compact, atomic JSON write. A stale temporary file is removed first so a
/// previous crash cannot leak into the next write.
pub(crate) fn write_json_atomic(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    if temporary.exists() { let _ = std::fs::remove_file(&temporary); }
    let body = serde_json::to_string(value).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, body).map_err(|error| error.to_string())?;
    if path.exists() { let _ = std::fs::remove_file(path); }
    std::fs::rename(&temporary, path).map_err(|error| error.to_string())
}

/// Backup files carry `version: 1`; anything else is treated as foreign.
pub(crate) fn parse_settings_backup(raw: &str) -> Option<(u64, u64)> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    if value.get("app").and_then(|v| v.as_str()) != Some("TeleDrive") { return None; }
    if value.get("version").and_then(|v| v.as_u64()) != Some(1) { return None; }
    let limit = value.get("cache_limit_gb")?.as_u64()?;
    let interval = value.get("sync_interval_min")?.as_u64()?;
    Some((clamp_cache_limit_gb(limit), clamp_sync_interval_min(interval)))
}

fn entry_from_json(item: &serde_json::Value) -> Option<SyncEntry> {
    Some(SyncEntry {
        size: item.get("size")?.as_u64()?,
        mtime_ms: item.get("mtime_ms")?.as_u64()?,
    })
}

/// Accepts both the flat map (`{"a.bin": {...}}`) and the wrapped form
/// (`{"app":"TeleDrive","version":2,"files":{...}}`).
pub(crate) fn parse_manifest_strict(raw: &str, local_dir: &Path) -> Option<HashMap<String, SyncEntry>> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    if value.is_array() {
        // Empty array is a valid, empty legacy manifest.
        return if value.as_array()?.is_empty() { Some(HashMap::new()) } else { None };
    }
    let files = match value.get("files").and_then(|v| v.as_object()) {
        Some(files) => files.clone(),
        None => value.as_object()?.clone(),
    };
    if files.contains_key("app") || files.contains_key("version") { return None; }
    let mut out = HashMap::new();
    for (name, item) in files {
        if crate::virtual_tree::normalize_rel(&name).is_none() { continue; }
        if let Some(entry) = entry_from_json(&item) {
            let _ = local_dir;
            out.insert(name.clone(), entry);
        }
    }
    Some(out)
}

/// Strict parse first, then legacy name list, then the backup copy. A corrupt
/// primary is rewritten from the backup so the next start is healthy again.
pub(crate) fn parse_manifest(raw: &str, local_dir: &Path) -> HashMap<String, SyncEntry> {
    if let Some(parsed) = parse_manifest_strict(raw, local_dir) { return parsed; }

    if let Ok(names) = serde_json::from_str::<Vec<String>>(raw) {
        let mut out = HashMap::new();
        for name in names {
            let path = local_dir.join(&name);
            let (size, mtime_ms) = std::fs::metadata(&path)
                .map(|m| (m.len(), super::paths::file_mtime_ms(&path)))
                .unwrap_or((0, 0));
            out.insert(name, SyncEntry { size, mtime_ms });
        }
        return out;
    }

    let backup_path = local_dir.join(INDEX_BACKUP);
    if let Ok(backup_raw) = std::fs::read_to_string(&backup_path) {
        if let Some(parsed) = parse_manifest_strict(&backup_raw, local_dir) {
            let _ = write_manifest(local_dir, &parsed);
            return parsed;
        }
    }
    HashMap::new()
}

/// Manifest is written atomically and the previous valid copy is kept.
pub(crate) fn write_manifest(local_dir: &Path, entries: &HashMap<String, SyncEntry>) -> Result<(), String> {
    let mut map = serde_json::Map::new();
    for (name, entry) in entries {
        map.insert(name.clone(), serde_json::json!({ "size": entry.size, "mtime_ms": entry.mtime_ms }));
    }
    let payload = serde_json::json!(map);
    let target = local_dir.join(INDEX_FILE);
    if target.exists() { let _ = std::fs::copy(&target, local_dir.join(INDEX_BACKUP)); }
    write_json_atomic(&target, &payload)
}

pub(crate) fn remove_manifest_entry(local_dir: &Path, name: &str) -> Result<(), String> {
    let path = local_dir.join(INDEX_FILE);
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let mut entries = parse_manifest(&raw, local_dir);
    if entries.remove(name).is_none() { return Ok(()); }
    write_manifest(local_dir, &entries)
}

/// Seconds since the epoch, used in generated file names.
pub(crate) fn chrono_like_time() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

/// UTC day as `YYYY-MM-DD`, used for the daily log file name.
pub(crate) fn file_day() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    format!("{:04}-{:02}-{:02}", year, month, day)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Kalıcı hata defteri: başarısız aktarımlar uygulama kapansa da kaybolmaz.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Failure {
    pub path: String,
    pub error: String,
    pub at_ms: u64,
}

pub fn load_failures(dir: &Path) -> Vec<Failure> {
    let raw = match std::fs::read_to_string(dir.join(FAILURES_FILE)) {
        Ok(text) => text,
        Err(_) => return Vec::new(),
    };
    serde_json::from_str::<Vec<Failure>>(&raw).unwrap_or_default()
}

pub fn save_failures(dir: &Path, failures: &[Failure]) {
    let path = dir.join(FAILURES_FILE);
    let tmp = dir.join(format!("{}.tmp", FAILURES_FILE));
    let body = serde_json::to_vec(failures).unwrap_or_default();
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

/// Hata satırından yol çıkarır: "belgeler/rapor.txt parça 2: ..." -> "belgeler/rapor.txt"
pub fn failure_path(line: &str) -> String {
    line.split([' ', ':']).find(|token| !token.is_empty()).unwrap_or(line).to_string()
}

/// Telegram'daki dosyaların yerel kopyası. Sürücü, yerelde olmayan dosyaları
/// da gösterebilsin diye açılışta yüklenir.
pub(crate) fn save_remote_index(dir: &Path, files: &[crate::virtual_tree::TreeFile]) {
    let path = dir.join(REMOTE_INDEX_FILE);
    // Boş liste, iyi indeksin üzerine yazmaz: ağ hatası yüzünden bir tur boş
    // döndüğünde kullanıcının arşivi sıfırlanmış gibi görünmesin.
    if files.is_empty() && std::fs::metadata(&path).map(|meta| meta.len() > 4).unwrap_or(false) {
        return;
    }
    let tmp = dir.join(format!("{}.tmp", REMOTE_INDEX_FILE));
    if let Ok(body) = serde_json::to_vec(files) {
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

pub(crate) fn load_remote_index(dir: &Path) -> Vec<crate::virtual_tree::TreeFile> {
    std::fs::read_to_string(dir.join(REMOTE_INDEX_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}
