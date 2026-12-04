//! TeleDrive shell.
//!
//! The window is only a face. The engine lives in the gateway process, so the
//! session and the mounted drive survive closing the window. Every command
//! below is a thin call into that process.

mod native;
pub mod engine;
pub mod update;
pub mod gateway;
pub mod single;
pub mod ipc;
pub mod system;
mod virtual_tree;

use serde_json::{json, Value};
use tauri::Manager;

fn client() -> Result<ipc::GatewayClient, String> {
    ipc::GatewayClient::discover()
        .ok_or_else(|| "Gateway çalışmıyor. Ayarlar → Genel bölümünden başlatın.".to_string())
}

fn get(path: &str) -> Result<Value, String> { client()?.get(path) }
fn post(path: &str, body: Value) -> Result<Value, String> { client()?.post(path, body) }

#[tauri::command]
async fn status() -> Result<Value, String> { get("/status") }

#[tauri::command]
async fn gateway_state() -> Value {
    let health = ipc::health();
    let mut payload = health.as_object().cloned().unwrap_or_default();
    let running = payload.get("running").and_then(|flag| flag.as_bool()).unwrap_or(false);
    payload.insert("installed".into(), json!(true));
    payload.insert("label".into(), json!(if running { "running" } else { "stopped" }));
    Value::Object(payload)
}

#[tauri::command]
async fn gateway_start() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| ipc::ensure_running())
        .await
        .map_err(|error| error.to_string())?
        .map(|client| json!({ "running": true, "port": client_port(&client) }))
}

fn client_port(_client: &ipc::GatewayClient) -> u16 { gateway::DEFAULT_PORT }

#[tauri::command]
async fn qr_start() -> Result<String, String> {
    let value = post("/qr/start", json!({}))?;
    ipc::unpack(value)?.as_str().map(|text| text.to_string())
        .ok_or_else(|| "Gateway beklenmeyen yanıt döndürdü".to_string())
}

#[tauri::command]
async fn qr_check() -> Result<String, String> {
    let value = get("/status")?;
    Ok(value.get("status").and_then(|item| item.as_str()).unwrap_or("waiting_scan").to_string())
}

#[tauri::command]
async fn qr_current() -> Result<String, String> {
    match ipc::GatewayClient::discover() {
        Some(client) => match client.get("/qr/current") {
            Ok(value) => Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string()),
            Err(_) => Ok(String::new()),
        },
        None => Ok(String::new()),
    }
}

#[tauri::command]
async fn qr_confirm(generation: u64) -> Result<String, String> {
    let value = post("/qr/confirm", json!({ "generation": generation }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("waiting_scan").to_string())
}

#[tauri::command]
async fn phone_start(phone: String) -> Result<(), String> {
    ipc::unpack_unit(post("/phone/start", json!({ "phone": phone }))?)
}

#[tauri::command]
async fn phone_confirm(code: String) -> Result<String, String> {
    let value = post("/phone/confirm", json!({ "code": code }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn password_confirm(password: String) -> Result<String, String> {
    let value = post("/password/confirm", json!({ "password": password }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn logout() -> Result<(), String> {
    ipc::unpack_unit(post("/logout", json!({}))?)
}

#[tauri::command]
async fn list_files() -> Result<Vec<engine::FileInfo>, String> {
    let value = get("/files")?;
    let inner = ipc::unpack(value)?;
    serde_json::from_value(inner).map_err(|error| error.to_string())
}

#[tauri::command]
async fn upload(path: String) -> Result<String, String> {
    let value = post("/upload", json!({ "path": path }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn download(id: i32, name: String) -> Result<String, String> {
    let value = post("/download", json!({ "id": id, "name": name }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn delete_file(id: i32, name: String) -> Result<(), String> {
    ipc::unpack_unit(post("/delete", json!({ "id": id, "name": name }))?)
}


#[tauri::command]
async fn clear_failures() -> Result<Value, String> {
    post("/failures/clear", json!({})).map(|_| json!({ "ok": true }))
}

#[tauri::command]
async fn sync_all() -> Result<Value, String> {
    post("/sync", json!({})).map(|value| {
        if value.get("ok").and_then(|flag| flag.as_bool()).unwrap_or(false) {
            json!({
                "uploaded": value.get("uploaded").and_then(|item| item.as_u64()).unwrap_or(0),
                "downloaded": value.get("downloaded").and_then(|item| item.as_u64()).unwrap_or(0),
                "error": value.get("error").cloned().unwrap_or(Value::Null),
            })
        } else {
            json!({ "uploaded": 0, "downloaded": 0, "error": value.get("error").cloned().unwrap_or(Value::Null) })
        }
    })
}

#[tauri::command]
async fn local_fingerprint() -> Result<Value, String> { get("/fingerprint") }

#[tauri::command]
async fn mount(letter: String) -> Result<(), String> {
    ipc::unpack_unit(post("/mount", json!({ "letter": letter }))?)
}

#[tauri::command]
async fn unmount(letter: String) -> Result<(), String> {
    ipc::unpack_unit(post("/unmount", json!({ "letter": letter }))?)
}

#[tauri::command]
async fn read_range(id: i32, name: String, offset: u64, length: u64) -> Result<String, String> {
    let value = post("/read_range", json!({ "id": id, "name": name, "offset": offset, "length": length }))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn get_settings() -> Result<Value, String> { get("/settings") }

#[tauri::command]
async fn set_settings(cache_limit_gb: u64, sync_interval_min: u64) -> Result<(), String> {
    ipc::unpack_unit(post("/settings", json!({
        "cache_limit_gb": cache_limit_gb,
        "sync_interval_min": sync_interval_min,
    }))?)
}

#[tauri::command]
async fn backup_settings() -> Result<String, String> {
    let value = post("/settings/backup", json!({}))?;
    Ok(ipc::unpack(value)?.as_str().unwrap_or("").to_string())
}

#[tauri::command]
async fn restore_settings() -> Result<Value, String> {
    post("/settings/restore", json!({}))
}

#[tauri::command]
async fn cleanup_cache() -> Result<Value, String> {
    post("/cache/cleanup", json!({}))
}

#[tauri::command]
async fn winfsp_status() -> Result<Value, String> { get("/winfsp") }

#[tauri::command]
async fn winfsp_install() -> Result<(), String> {
    ipc::unpack_unit(post("/winfsp/install", json!({}))?)
}

#[tauri::command]
async fn drive_status() -> Result<Value, String> { get("/drives") }

#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<(), String> {
    ipc::unpack_unit(post("/autostart", json!({ "enabled": enabled }))?)
}

#[tauri::command]
async fn open_folder() -> Result<(), String> {
    ipc::unpack_unit(post("/folder/open", json!({}))?)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
// ---------------------------------------------------------------- güncelleme

#[tauri::command]
async fn update_status() -> serde_json::Value {
    serde_json::json!(update::snapshot())
}

/// GitHub'ı sorar. Yeni sürüm varsa indirmeyi arka planda başlatır ve hemen
/// döner; arayüz `update_status` ile ilerlemeyi izler.
#[tauri::command]
async fn update_check() -> Result<serde_json::Value, String> {
    let release = match update::check_latest() {
        Ok(Some(release)) => release,
        Ok(None) => {
            update::state::clear_available();
            return Ok(serde_json::json!(update::snapshot()));
        }
        Err(error) => {
            update::state::set_error(&error);
            return Err(error);
        }
    };

    let planned = update::download::setup_path(&release.version);
    update::state::set_latest(&release.version, &planned.to_string_lossy(), release.size);
    update::state::set_downloading(true);

    tauri::async_runtime::spawn_blocking(move || match update::download_release(&release) {
        Ok(path) => update::state::set_ready(&path.to_string_lossy(), release.size),
        Err(error) => update::state::set_error(&error),
    });

    Ok(serde_json::json!(update::snapshot()))
}

/// Sıra sabittir ve bozulmaz: sürücü sökülür, motor durur, sonra kurulum.
/// Sürücü takılıyken dosya değiştirmek veri kaybı riskidir.
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let state = update::snapshot();
    if !state.ready || state.setup.is_empty() {
        return Err("Kurulum paketi hazır değil".into());
    }
    let setup = std::path::PathBuf::from(&state.setup);
    if !setup.exists() {
        return Err("Kurulum paketi bulunamadı; yeniden indirilmeli".into());
    }

    // 1) Motor kapanır: sürücü sökülür, oturum güvenle bırakılır.
    if let Some(client) = ipc::GatewayClient::discover() {
        // sign_out:false — güncelleme oturumu silmez; yoksa yeni sürüm açıldığında
        // kullanıcı yeniden QR okutmak zorunda kalırdı.
        let _ = client.post("/shutdown", serde_json::json!({ "allowed_yes": true, "sign_out": false }));
    }

    // 2) Kısa bekleme: sürücü sökme işlemi bitmeden dosya değiştirilmez.
    std::thread::sleep(std::time::Duration::from_millis(1200));

    // 3) Betik yazılır ve ayrı süreçte başlatılır; uygulama hemen çıkar.
    let exe = std::env::current_exe().map_err(|e| format!("Uygulama yolu okunamadı: {}", e))?;
    let script = update::apply::write_script(&setup, &exe)?;
    update::apply::run_script(&script)?;

    app.exit(0);
    Ok(serde_json::json!({ "ok": true }))
}


pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            use tauri::menu::{Menu, MenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

            // Bring the engine up in the background; the banner appears if this fails.
            std::thread::spawn(|| { let _ = ipc::ensure_running(); });


            let show = MenuItem::with_id(app, "show", "Pencereyi Göster", true, None::<&str>)?;
            let clean = MenuItem::with_id(app, "clean", "Önbelleği Temizle", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &clean, &quit])?;
            let mut builder = TrayIconBuilder::new().menu(&menu).tooltip("TeleDrive — Telegram Sanal Sürücü");
            if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")) {
                builder = builder.icon(icon.clone());
                if let Some(window) = app.get_webview_window("main") { let _ = window.set_icon(icon); }
            }
            builder
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| {
                    match event.id().as_ref() {
                        "quit" => app.exit(0),
                        "clean" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                                let _ = window.eval("window.dispatchEvent(new CustomEvent('td-clean-cache'))");
                            }
                        }
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        _ => {}
                    }
                })
                .build(app)?;
            // `--tray`: oturum açılışında pencere görünmesin. Gizleme, pencere
            // oluştuktan sonra yapılmalı; setup'ın başında çağrılırsa tutmuyor.
            if std::env::args().any(|arg| arg == "--tray") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window.hide();
                    }
                });
            }
            Ok(())
        })
        // Closing the window hides the shell; the gateway keeps running.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        
.invoke_handler(tauri::generate_handler![clear_failures, 
            status, gateway_state, gateway_start,
            qr_start, qr_current, qr_confirm, phone_start, phone_confirm, password_confirm, logout,
            list_files, upload, download, delete_file, sync_all, local_fingerprint,
            mount, unmount, read_range,
            get_settings, set_settings, backup_settings, restore_settings, cleanup_cache,
            winfsp_status, winfsp_install, drive_status, set_autostart, open_folder,
            update_status, update_check, update_install,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Geliştirme sondası: ham motoru V: harfine bağlar, 12 saniye açık tutar.
/// Yalnızca motorun gerçekten çalıştığını ölçmek için; üretimde kullanılmaz.
pub fn native_probe(letter: &str, seconds: u64) -> Result<String, String> {
    use std::sync::{Arc, Mutex};
    let root = std::path::PathBuf::from("C:/Users/Burak/TeleDriveVirtual");
    // Gerçek mount ile aynı durum: uzan index ve gateway adresi yüklü.
    // Böylece sondada talep üzerine indirme yolu da ölçülebiliyor.
    let appdata = std::env::var("APPDATA")
        .unwrap_or_else(|_| "C:/Users/Burak/AppData/Roaming".to_string());
    let index = std::path::Path::new(&appdata).join("TeleDrive/remote-index.json");
    let remote = std::fs::read_to_string(index)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<crate::virtual_tree::TreeFile>>(&raw).ok())
        .unwrap_or_default();
    let remote = Arc::new(Mutex::new(remote));
    let gateway = crate::gateway::read_config().and_then(|config| {
        Some((
            config.get("port")?.as_u64()? as u16,
            config.get("token")?.as_str()?.to_string(),
        ))
    });
    let gateway = Arc::new(Mutex::new(gateway));
    let host = native::NativeHost::mount(root, letter, remote, gateway)?;
    let label = host.mount_label();
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    drop(host);
    Ok(format!("{} bağlandı ve kaldırıldı", label))
}
