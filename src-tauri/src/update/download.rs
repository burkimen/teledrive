//! Kurulum paketini arka planda indirir ve bütünlüğünü doğrular.
//!
//! Yarım inen dosya asla kullanılmaz: her şey `.part` üzerinde birikir,
//! doğrulama geçince hedef ada taşınır. Böylece elektrik kesintisi ya da
//! kopan bağlantı bozuk bir kurulum bırakmaz.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::Release;

/// İndirme klasörü: `%APPDATA%\TeleDrive\updates`.
pub fn updates_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    Path::new(&base).join("TeleDrive").join("updates")
}

/// Sürüme özel dosya adı; aynı sürüm iki kez inmez.
pub fn setup_path(version: &str) -> PathBuf {
    let clean = version.trim_start_matches('v');
    updates_dir().join(format!("TeleDrive_{}_x64-setup.exe", clean))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

/// İndirir, doğrular, hazır yolu döndürür. Var olan sağlam dosya yeniden inmez.
pub fn download_release(release: &Release) -> Result<PathBuf, String> {
    let target = setup_path(&release.version);
    if target.exists() {
        let size = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        if release.size == 0 || size == release.size {
            return Ok(target);
        }
        // Yarım ya da bozuk: temiz başla.
        let _ = std::fs::remove_file(&target);
    }

    std::fs::create_dir_all(updates_dir()).map_err(|e| format!("Klasör açılamadı: {}", e))?;
    let partial = target.with_extension("part");
    let _ = std::fs::remove_file(&partial);

    let response = ureq::get(&release.url)
        .set("User-Agent", super::USER_AGENT)
        .timeout(std::time::Duration::from_secs(600))
        .call()
        .map_err(|e| format!("İndirme başlatılamadı: {}", e))?;

    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&partial).map_err(|e| format!("Dosya açılamadı: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut written: u64 = 0;

    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&partial);
                return Err(format!("Bağlantı koptu: {}", e));
            }
        };
        hasher.update(&buffer[..read]);
        if let Err(e) = file.write_all(&buffer[..read]) {
            let _ = std::fs::remove_file(&partial);
            return Err(format!("Yazılamadı: {}", e));
        }
        written += read as u64;
    }
    let _ = file.flush();

    if release.size > 0 && written != release.size {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("Eksik indi: {} / {} bayt", written, release.size));
    }

    if !release.sha256.is_empty() {
        let actual = hex(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(&release.sha256) {
            let _ = std::fs::remove_file(&partial);
            return Err(format!("Bütünlük doğrulanamadı ({} != {})", &actual[..12], &release.sha256[..12.min(release.sha256.len())]));
        }
    }

    std::fs::rename(&partial, &target).map_err(|e| format!("Yerine konamadı: {}", e))?;
    Ok(target)
}

/// Diskte indirilmiş kurulum paketini arar.
///
/// Durum bellekte tutulduğu için ayrı bir süreç (komut satırı) arayüzün
/// indirdiğini göremez; dosyanın kendisi tek ortak gerçektir.
pub fn find_setup() -> Option<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in std::fs::read_dir(updates_dir()).ok()?.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("TeleDrive_") || !name.ends_with(".exe") || !name.contains("setup") {
            continue;
        }
        // Eski bir paket diskte duruyorsa sürüm düşürmeye yol açmasın.
        let version = name
            .trim_start_matches("TeleDrive_")
            .split("_x64")
            .next()
            .unwrap_or("");
        if !super::is_newer(version, &super::current_version()) {
            continue;
        }
        let Some(modified) = entry.metadata().and_then(|m| m.modified()).ok() else { continue };
        if best.as_ref().map(|(stamp, _)| modified > *stamp).unwrap_or(true) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, path)| path)
}
