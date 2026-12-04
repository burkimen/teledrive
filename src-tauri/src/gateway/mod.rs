//! Background gateway: the only process that owns the engine.
//!
//! The window is a shell. When it closes, this process keeps the session
//! alive and the drive mounted. It is stopped deliberately from a terminal
//! with `teledrive gateway stop --allowed-yes`, which unmounts the drive and
//! signs out before the process ends.

pub mod routes_auth;
pub mod routes_data;
pub mod routes_system;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde_json::json;
use tokio::sync::Mutex;

use crate::engine::Engine;

pub const DEFAULT_PORT: u16 = 17891;
const TOKEN_HEADER: &str = "x-teledrive-token";

/// Shared state of the gateway process.
pub struct GatewayState {
    pub engine: tokio::sync::Mutex<crate::engine::Engine>,
    /// Bağlı sanal sürücü. `None` ise hiçbir harf bağlı değil.
    pub drive: std::sync::Mutex<Option<crate::native::NativeHost>>,
    /// Aktarım sayacı motordan ayrı tutulur: senkron sürerken motor kilidi
    /// doludur, ilerleme yine de okunabilmeli.
    pub progress: std::sync::Arc<crate::virtual_tree::TransferProgress>,
    /// Motor meşgulken döndürülecek son durum.
    pub last_status: std::sync::Mutex<Option<serde_json::Value>>,
}

pub type SharedState = Arc<GatewayState>;

pub fn config_path() -> PathBuf {
    let appdata = std::env::var("APPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    appdata.join("TeleDrive").join("gateway.json")
}

pub fn read_config() -> Option<serde_json::Value> {
    let raw = std::fs::read_to_string(config_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_config(port: u16, token: &str) {
    let path = config_path();
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    let body = json!({ "port": port, "token": token, "pid": std::process::id() });
    let _ = std::fs::write(&path, serde_json::to_string(&body).unwrap_or_default());
}

pub fn clear_config() {
    let _ = std::fs::remove_file(config_path());
}

/// True when a gateway answers on the recorded port with the recorded token.
pub fn is_running() -> bool {
    let Some(config) = read_config() else { return false };
    let Some(port) = config.get("port").and_then(|value| value.as_u64()) else { return false };
    let Some(token) = config.get("token").and_then(|value| value.as_str()) else { return false };
    match ureq::get(&format!("http://127.0.0.1:{}/health", port))
        .set(TOKEN_HEADER, token)
        .timeout(std::time::Duration::from_secs(2))
        .call()
    {
        Ok(response) => response.status() == 200,
        Err(_) => false,
    }
}

/// Every route except `/health` requires the token written to gateway.json.
async fn require_token(State(token): State<String>, headers: HeaderMap, request: Request, next: Next) -> Result<Response, StatusCode> {
    let provided = headers.get(TOKEN_HEADER).and_then(|value| value.to_str().ok()).unwrap_or("");
    if provided == token {
        Ok(next.run(request).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

pub async fn serve(port: u16, token: String) -> Result<(), String> {
    let engine = Engine::new();
    let progress = engine.progress.clone();
    let state: SharedState = Arc::new(GatewayState {
        engine: Mutex::new(engine),
        drive: std::sync::Mutex::new(None),
        progress,
        last_status: std::sync::Mutex::new(None),
    });

    {
        let mut engine = state.engine.lock().await;
        engine.log(format!("Telegram kimliği: {}", crate::engine::credentials::source()));
    }

    // QR yoklaması motorun kendi içinde döner: arayüzün zamanlayıcısına
    // bağlı kalmaz, ekran kapansa da onay yakalanır.
    {
        let watcher = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                let mut engine = watcher.engine.lock().await;
                if engine.status == "waiting_scan" && engine.qr_token.is_some() {
                    engine.qr_tick().await;
                } else if engine.status != "authorized" && engine.qr_token.is_none() {
                    // Arayüz açılmayı beklesin diye değil: kod her zaman hazır olsun.
                    if engine.qr_start().await.is_err() { /* ağ hatası: sonraki tur */ }
                }
            }
        });
    }

    let protected = Router::new()
        .route("/status", get(routes_data::status))
        .route("/qr/start", post(routes_auth::qr_start))
        .route("/qr/current", get(routes_auth::qr_current))
        .route("/sessions", get(routes_auth::sessions))
        .route("/qr/confirm", post(routes_auth::qr_confirm))
        .route("/phone/start", post(routes_auth::phone_start))
        .route("/phone/confirm", post(routes_auth::phone_confirm))
        .route("/password/confirm", post(routes_auth::password_confirm))
        .route("/logout", post(routes_auth::logout))
        .route("/sync", post(routes_data::sync_all))
        .route("/files", get(routes_data::list_files))
        .route("/download", post(routes_data::download))
        .route("/upload", post(routes_data::upload))
        .route("/delete", post(routes_data::delete_file))
        .route("/failures/clear", post(routes_data::clear_failures))
        .route("/diagnose", post(routes_data::diagnose))
        .route("/cleanup", post(routes_data::cleanup_duplicates))
        .route("/settings", get(routes_data::get_settings).post(routes_data::set_settings))
        .route("/settings/backup", post(routes_data::backup_settings))
        .route("/settings/restore", post(routes_data::restore_settings))
        .route("/cache/cleanup", post(routes_data::cleanup_cache))
        .route("/winfsp", get(routes_system::winfsp_status))
        .route("/winfsp/install", post(routes_system::winfsp_install))
        .route("/drives", get(routes_system::drive_status))
        .route("/mount", post(routes_system::mount))
        .route("/unmount", post(routes_system::unmount))
        .route("/autostart", post(routes_system::set_autostart))
        .route("/fingerprint", get(routes_system::fingerprint))
        .route("/folder/open", post(routes_system::open_folder))
        .route("/read_range", post(routes_system::read_range))
        .route("/shutdown", post(routes_system::shutdown))
        .route_layer(middleware::from_fn_with_state(token.clone(), require_token))
        .with_state(state.clone());

    let router = Router::new()
        .route("/health", get(|| async { axum::Json(json!({ "ok": true })) }))
        .merge(protected);

    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(address).await
        .map_err(|error| format!("Gateway portu açılamadı ({}): {}", port, error))?;
    write_config(port, &token);


    // Açılışta sürücüyü kendiliğinden bağla: kullanıcı her seferinde "Bağla"
    // düğmesine basmak zorunda kalmasın. Oturum yoksa hiç denenmez.
    {
        let (root, remote) = {
            let engine = state.engine.lock().await;
            if engine.session_path.exists() {
                (Some(engine.local_dir.clone()), Some(engine.remote_index.clone()))
            } else {
                (None, None)
            }
        };
        if let (Some(root), Some(remote)) = (root, remote) {
            let remote = std::sync::Arc::new(std::sync::Mutex::new(remote));
            let gateway = std::sync::Arc::new(std::sync::Mutex::new(
                read_config().and_then(|config| {
                    let port = config.get("port")?.as_u64()? as u16;
                    let token = config.get("token")?.as_str()?.to_string();
                    Some((port, token))
                }),
            ));
            if let Ok(host) = crate::native::NativeHost::mount(root, "T", remote, gateway) {
                if let Ok(mut slot) = state.drive.lock() { *slot = Some(host); }
            }
        }
    }

    let result = axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|error| error.to_string());

    clear_config();
    result
}


/// Terminal entry point: `teledrive gateway run|status|stop --allowed-yes`.
pub fn cli(args: &[String]) -> i32 {
    let command = args.first().map(|value| value.as_str()).unwrap_or("status");
    match command {
        "status" => {
            let running = is_running();
            println!("gateway: {}", if running { "running" } else { "stopped" });
            if running { 0 } else { 1 }
        }
        "stop" => {
            if !args.iter().any(|value| value == "--allowed-yes") {
                println!("Refusing to stop: pass --allowed-yes to unmount the drive and end the session.");
                return 2;
            }
            let Some(config) = read_config() else { println!("gateway: not running"); return 1; };
            let port = config.get("port").and_then(|value| value.as_u64()).unwrap_or(DEFAULT_PORT as u64);
            let token = config.get("token").and_then(|value| value.as_str()).unwrap_or("").to_string();
            let result = ureq::post(&format!("http://127.0.0.1:{}/shutdown", port))
                .set(TOKEN_HEADER, &token)
                .send_json(json!({ "allowed_yes": true }));
            match result {
                Ok(_) => { clear_config(); println!("gateway: stopping, drive unmounted"); 0 }
                Err(error) => { println!("gateway: stop failed ({})", error); 1 }
            }
        }
        "run" => {
            let port = std::env::var("TELEDRIVE_PORT").ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(DEFAULT_PORT);
            let token = format!("{}-{}", std::process::id(), nonce());
            let runtime = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime,
                Err(error) => { eprintln!("gateway: runtime ({})", error); return 1; }
            };
            match runtime.block_on(serve(port, token)) {
                Ok(()) => 0,
                Err(error) => { eprintln!("gateway: {}", error); 1 }
            }
        }
        other => { println!("unknown gateway command: {}", other); 2 }
    }
}

fn nonce() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_string()
}