//! Path safety, part naming, atomic downloads and cache bookkeeping.

use std::path::{Path, PathBuf};

pub(crate) fn file_mtime_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn file_changed(previous: &super::support::SyncEntry, size: u64, mtime_ms: u64) -> bool {
    previous.size != size || previous.mtime_ms != mtime_ms
}

/// Files present in the manifest are the only cleanup candidates; anything
/// still waiting to be uploaded must never be deleted.
pub(crate) fn cleanup_candidates(local_dir: &Path) -> Vec<(std::time::SystemTime, PathBuf, u64)> {
    let raw = std::fs::read_to_string(local_dir.join(".teledrive_index.json")).unwrap_or_default();
    let uploaded = super::support::parse_manifest(&raw, local_dir);
    let mut items = Vec::new();
    // Alt klasörler de taranır: aksi halde sınıra yalnız kökteki dosyalar
    // sayılıyor ve klasör içindekiler hiç temizlenmiyordu.
    fn walk(root: &Path, current: &Path, uploaded: &std::collections::HashMap<String, super::support::SyncEntry>, items: &mut Vec<(std::time::SystemTime, PathBuf, u64)>) {
        let Ok(entries) = std::fs::read_dir(current) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') { continue; }
            if path.is_dir() {
                walk(root, &path, uploaded, items);
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else { continue };
            let key = relative.to_string_lossy().replace('\\', "/");
            if !uploaded.contains_key(&key) { continue; }
            if let Ok(metadata) = entry.metadata() {
                if let Ok(modified) = metadata.modified() {
                    if metadata.is_file() { items.push((modified, path, metadata.len())); }
                }
            }
        }
    }
    walk(local_dir, local_dir, &uploaded, &mut items);
    items
}

pub(crate) fn record_existing_synced(
    local_dir: &Path,
    name: &str,
    entries: &mut std::collections::HashMap<String, super::support::SyncEntry>,
) {
    let path = local_dir.join(name);
    if let Ok(metadata) = std::fs::metadata(&path) {
        if metadata.is_file() {
            entries.insert(name.to_string(), super::support::SyncEntry {
                size: metadata.len(),
                mtime_ms: file_mtime_ms(&path),
            });
        }
    }
}

pub(crate) fn collect_tree_files(root: &Path) -> Vec<(String, PathBuf, u64, u64)> {
    let mut out = Vec::new();
    fn walk(root: &Path, current: &Path, out: &mut Vec<(String, PathBuf, u64, u64)>) {
        let Ok(entries) = std::fs::read_dir(current) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') { continue; }
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(metadata) = entry.metadata() {
                // 0 bayt = yarım kalmış indirme ya da boş kabuk dosya. Yüklemeye
                // kalkışırsa Telegram FILE_PARTS_INVALID döner ve tek dosya
                // yüzünden bütün senkron düşerdi.
                if metadata.len() == 0 { continue; }
                if let Ok(relative) = path.strip_prefix(root) {
                    let rel = relative.to_string_lossy().replace('\\', "/");
                    out.push((rel, path.clone(), metadata.len(), file_mtime_ms(&path)));
                }
            }
        }
    }
    walk(root, root, &mut out);
    out
}

/// Hidden and unique: two concurrent downloads of the same name must not
/// share a temporary file.
pub(crate) fn download_tmp_path(local_dir: &Path, name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let tick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    local_dir.join(format!(".{}.{}-{}.tdpart", safe_remote_name(name), tick, serial))
}

pub(crate) fn discard_tmp(path: &Path) { let _ = std::fs::remove_file(path); }

pub(crate) fn download_backup_path(target: &Path) -> PathBuf {
    let mut name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    name.push_str(".tdbak");
    target.with_file_name(name)
}

/// Moves the finished temporary file onto the real target atomically; the
/// existing target is never touched before the new content is complete.
pub(crate) fn finalize_download(tmp: &Path, target: &Path) -> Result<(), String> {
    if !tmp.exists() {
        return Err("Geçici indirme dosyası bulunamadı; hedef dosyaya dokunulmadı.".into());
    }
    let backup = download_backup_path(target);
    let had_target = target.exists();
    if had_target {
        std::fs::rename(target, &backup)
            .map_err(|error| format!("Mevcut dosya yedeklenemedi: {}", error))?;
    }
    match std::fs::rename(tmp, target) {
        Ok(()) => {
            if had_target { let _ = std::fs::remove_file(&backup); }
            Ok(())
        }
        Err(error) => {
            if had_target { let _ = std::fs::rename(&backup, target); }
            Err(format!("İndirilen dosya yerine konamadı: {}", error))
        }
    }
}

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub(crate) fn safe_remote_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let mut cleaned: String = base
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() { cleaned = "dosya".to_string(); }
    let stem = cleaned.split('.').next().unwrap_or("").to_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) { cleaned = format!("_{}", cleaned); }
    if cleaned.chars().count() > 180 { cleaned = cleaned.chars().take(180).collect(); }
    cleaned
}

/// Only the fixed three-digit form is a part: `film.mkv.part000`.
pub(crate) fn parse_part_name(name: &str) -> Option<(&str, usize)> {
    let (base, tail) = name.rsplit_once(".part")?;
    if base.is_empty() { return None; }
    if tail.len() != 3 || !tail.chars().all(|c| c.is_ascii_digit()) { return None; }
    Some((base, tail.parse::<usize>().ok()?))
}

pub(crate) fn parts_are_contiguous(indices: &[usize]) -> bool {
    let mut sorted = indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted.len() >= 2 && sorted[0] == 0 && sorted.iter().enumerate().all(|(i, v)| *v == i)
}

pub(crate) fn is_stale_temp_name(name: &str) -> bool {
    name.ends_with(".tdpart") || (name.starts_with("td_part_") && name.ends_with(".bin"))
}

pub(crate) fn sync_error_summary(manifest_errors: &[String], download_errors: &[String]) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if !download_errors.is_empty() {
        parts.push(format!("{} dosya indirilemedi: {}", download_errors.len(), download_errors.join(" | ")));
    }
    if !manifest_errors.is_empty() {
        parts.push(format!("Manifest güncellenemedi: {}", manifest_errors.join(" | ")));
    }
    if parts.is_empty() { None } else { Some(parts.join(" · ")) }
}

pub(crate) fn message_offset(id: i32) -> i32 { id.saturating_add(1) }

pub(crate) fn is_requested_message(requested: i32, got: i32) -> bool { requested == got }
