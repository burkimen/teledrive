//! Telegram uygulama kimliği.
//!
//! Varsayılan kimlik (2040) herkese açık bir istemciye aittir ve cihaz
//! listesinde o istemcinin adıyla görünür. Kendi kimliğini kullanmak için
//! `%APPDATA%\TeleDrive\api.json` dosyasına `{"api_id": 123, "api_hash": "..."}`
//! yazmak yeterli. Dosya depoya girmez; sırlar kaynak koduna gömülmez.

use std::sync::OnceLock;

const DEFAULT_API_ID: i32 = 2040;
const DEFAULT_API_HASH: &str = "b18441a1ff607e10a989891a5462e627";

struct Identity {
    api_id: i32,
    api_hash: String,
    custom: bool,
}

fn load() -> &'static Identity {
    static SLOT: OnceLock<Identity> = OnceLock::new();
    SLOT.get_or_init(|| {
        let path = std::env::var("APPDATA")
            .map(|base| std::path::PathBuf::from(base).join("TeleDrive").join("api.json"))
            .ok();
        if let Some(path) = path {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
                    let id = value.get("api_id").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                    let hash = value.get("api_hash").and_then(|v| v.as_str()).unwrap_or("");
                    // Eksik ya da bozuk dosya varsayılana düşer; uygulama açılmaz kalmaz.
                    if id > 0 && hash.len() == 32 {
                        return Identity { api_id: id, api_hash: hash.to_string(), custom: true };
                    }
                }
            }
        }
        Identity { api_id: DEFAULT_API_ID, api_hash: DEFAULT_API_HASH.to_string(), custom: false }
    })
}

pub fn api_id() -> i32 { load().api_id }
pub fn api_hash() -> String { load().api_hash.clone() }

/// Tanı satırı: kimliğin nereden geldiğini tek bakışta söyler.
pub fn source() -> &'static str {
    if load().custom { "api.json (özel)" } else { "varsayılan 2040" }
}
