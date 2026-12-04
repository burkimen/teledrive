//! Güncelleme: sürüm kontrolü, indirme ve güvenli takas.
//!
//! Tasarım kuralı: hiçbir adım çalışan sürücüyü riske atmaz. İndirme ve
//! doğrulama arka planda olur; takas yalnız kullanıcı onayıyla ve sürücü
//! söküldükten sonra yapılır.

pub mod apply;
pub mod download;
pub mod state;

pub use download::download_release;
pub use state::{snapshot, UpdateStatus};

/// Güncellemelerin kaynağı.
pub const REPO: &str = "burkimen/teledrive";
const USER_AGENT: &str = "TeleDrive-Updater";

/// GitHub'dan gelen sürüm bilgisi.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub published: String,
}

pub fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// "3.6.0" / "v3.6.0" → (3, 6, 0). Eksik ya da bozuk parça 0 sayılır.
fn parts(version: &str) -> (u64, u64, u64) {
    let clean = version.trim().trim_start_matches('v');
    let mut it = clean.split('.').map(|p| {
        p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()
            .parse::<u64>().unwrap_or(0)
    });
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Yeni sürüm gerçekten daha mı ileride? Aynı sürüm güncelleme sayılmaz.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    parts(candidate) > parts(current)
}

/// Release varlıkları arasından Windows kurulum paketini seçer.
fn pick_setup(assets: &serde_json::Value) -> Option<(String, u64, String)> {
    let list = assets.as_array()?;
    for asset in list {
        let name = asset.get("name")?.as_str()?;
        if !name.to_lowercase().ends_with("-setup.exe") { continue; }
        let url = asset.get("browser_download_url")?.as_str()?.to_string();
        let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        let digest = asset.get("digest").and_then(|v| v.as_str()).unwrap_or("");
        return Some((url, size, digest.trim_start_matches("sha256:").to_string()));
    }
    None
}

/// En son sürümü sorar. Ağ hatası bir hata döner; yeni sürüm yoksa `None`.
pub fn check_latest() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", REPO);
    let response = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(20))
        .call();

    let body: serde_json::Value = match response {
        Ok(response) => response.into_json().map_err(|e| format!("Yanıt okunamadı: {}", e))?,
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub {} döndü", code)),
        Err(error) => return Err(format!("Sunucuya ulaşılamadı: {}", error)),
    };

    let version = body.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if version.is_empty() { return Err("Sürüm etiketi okunamadı".into()); }

    let current = current_version();
    if !is_newer(&version, &current) {
        return Ok(None);
    }

    let assets = body.get("assets").cloned().unwrap_or(serde_json::Value::Null);
    let Some((url, size, sha256)) = pick_setup(&assets) else {
        return Err("Yeni sürüm var ama Windows kurulum paketi bulunamadı".into());
    };

    Ok(Some(Release {
        version,
        notes: body.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        url,
        size,
        sha256,
        published: body.get("published_at").and_then(|v| v.as_str()).unwrap_or("").to_string(),
    }))
}

/// Terminal arayüzü: `teledrive update status|check`.
/// Arayüz olmadan da güncelleme akışı sınanabilsin diye var.
pub fn cli(args: &[String]) -> i32 {
    let command = args.first().map(|v| v.as_str()).unwrap_or("status");
    match command {
        "status" => {
            let state = snapshot();
            println!("current: {}", state.current);
            println!("latest: {}", if state.latest.is_empty() { "-" } else { &state.latest });
            println!("ready: {}", state.ready);
            if !state.error.is_empty() { println!("error: {}", state.error); }
            0
        }
        "check" => {
            println!("current: {}", current_version());
            match check_latest() {
                Ok(None) => { println!("latest: (yok) — en son sürümdesin"); 0 }
                Ok(Some(release)) => {
                    println!("latest: {}", release.version);
                    println!("size: {:.2} MB", release.size as f64 / 1048576.0);
                    match download_release(&release) {
                        Ok(path) => {
                            println!("downloaded: {}", path.display());
                            state::set_ready(&path.to_string_lossy(), release.size);
                            println!("sha256: ok");
                            0
                        }
                        Err(error) => { println!("error: {}", error); 1 }
                    }
                }
                Err(error) => { println!("error: {}", error); 1 }
            }
        }
        "apply" => {
            // Elle takas: arayüz olmadan da denenebilsin. Sıra korunur.
            let path = match args.get(1) {
                Some(explicit) => std::path::PathBuf::from(explicit),
                None => {
                    let state = snapshot();
                    let remembered = std::path::PathBuf::from(&state.setup);
                    match remembered.exists().then_some(remembered).or_else(download::find_setup) {
                        Some(path) => path,
                        None => {
                            println!("error: hazır paket yok, önce `update check`");
                            return 1;
                        }
                    }
                }
            };
            if !path.exists() { println!("error: paket bulunamadı: {}", path.display()); return 1; }
            let exe = match std::env::current_exe() {
                Ok(exe) => exe,
                Err(error) => { println!("error: {}", error); return 1; }
            };
            match apply::write_script(&path, &exe).and_then(|script| apply::run_script(&script)) {
                Ok(()) => { println!("handing over to installer: {}", path.display()); 0 }
                Err(error) => { println!("error: {}", error); 1 }
            }
        }
        other => { println!("unknown update command: {}", other); 2 }
    }
}
