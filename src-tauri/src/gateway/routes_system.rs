//! System routes: driver detection, mounting, autostart and shutdown.

use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use super::SharedState;
use crate::system;

fn ok() -> Json<Value> { Json(json!({ "ok": true })) }
fn fail(error: String) -> Json<Value> { Json(json!({ "ok": false, "error": error })) }

pub async fn winfsp_status(State(_state): State<SharedState>) -> Json<Value> {
    Json(system::winfsp_status())
}

pub async fn winfsp_install(State(_state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    match system::winfsp_install() { Ok(()) => ok(), Err(error) => fail(error) }
}

pub async fn drive_status(State(_state): State<SharedState>) -> Json<Value> {
    Json(system::drive_status())
}

pub async fn mount(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let raw = body.get("letter").and_then(|value| value.as_str()).unwrap_or("T");
    let letter = match system::normalize_drive_letter(raw) {
        Ok(letter) => letter,
        Err(error) => return fail(error),
    };

    let (root, remote) = {
        let engine = state.engine.lock().await;
        let remote: Vec<crate::virtual_tree::TreeFile> = engine.remote_index.clone();
        (engine.local_dir.clone(), std::sync::Arc::new(std::sync::Mutex::new(remote)))
    };
    let gateway = std::sync::Arc::new(std::sync::Mutex::new(
        crate::gateway::read_config().and_then(|config| {
            let port = config.get("port")?.as_u64()? as u16;
            let token = config.get("token")?.as_str()?.to_string();
            Some((port, token))
        }),
    ));

    let mut slot = match state.drive.lock() {
        Ok(slot) => slot,
        Err(_) => return fail("Sürücü kilidi bozuldu".into()),
    };
    // Önceki bağlantı varsa düşürülür; aynı harfe iki birim bağlanamaz.
    slot.take();
    match crate::native::NativeHost::mount(root, &letter, remote, gateway) {
        Ok(host) => { *slot = Some(host); ok() }
        Err(error) => fail(error),
    }
}



pub async fn unmount(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let raw = body.get("letter").and_then(|value| value.as_str()).unwrap_or("T");
    let letter = match system::normalize_drive_letter(raw) {
        Ok(letter) => letter,
        Err(error) => return fail(error),
    };
    if let Ok(mut slot) = state.drive.lock() { slot.take(); }
    for _ in 0..30 {
        if !system::test_path_is_true(&letter) { return ok(); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    fail(format!("{}: kaldırıldı ama Test-Path hâlâ True diyor; doğrulanamadı.", letter))
}

pub async fn set_autostart(State(_state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let enabled = body.get("enabled").and_then(|value| value.as_bool()).unwrap_or(false);
    match system::set_autostart(enabled) { Ok(()) => ok(), Err(error) => fail(error) }
}

pub async fn fingerprint(State(state): State<SharedState>) -> Json<Value> {
    let engine = state.engine.lock().await;
    Json(system::fingerprint_payload(&engine.local_dir))
}

pub async fn open_folder(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let engine = state.engine.lock().await;
    match system::open_folder_at(&engine.local_dir) { Ok(()) => ok(), Err(error) => fail(error) }
}

/// Streaming reads: only the requested byte window is fetched from Telegram.
pub async fn read_range(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    use base64::Engine as _;
    let id = body.get("id").and_then(|value| value.as_i64()).unwrap_or(0) as i32;
    let name = body.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let offset = body.get("offset").and_then(|value| value.as_u64()).unwrap_or(0);
    let length = body.get("length").and_then(|value| value.as_u64()).unwrap_or(0);
    if length == 0 || length > 32 * 1024 * 1024 {
        return fail("İstenen aralık 0 veya 32 MB'dan büyük".into());
    }
    let mut engine = state.engine.lock().await;
    match engine.download_range(id, name, offset, length).await {
        Ok(bytes) => Json(json!({
            "ok": true,
            "value": base64::engine::general_purpose::STANDARD.encode(bytes),
        })),
        Err(error) => fail(error),
    }
}

/// Deliberate shutdown from a terminal. It refuses to guess: the caller must
/// pass `allowed_yes`, and the drive is unmounted before the session ends.
pub async fn shutdown(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let allowed = body.get("allowed_yes").and_then(|value| value.as_bool()).unwrap_or(false);
    if !allowed {
        return fail("shutdown requires allowed_yes".into());
    }
    
    // `sign_out` varsayılan olarak açıktır (kontrollü kapatma oturumu da kapatır),
    // ama güncelleme gibi durumlarda kapatılmaz: sürücü sökülür, süreç çıkar,
    // Telegram oturumu cihazda kalır ve yeni sürüm kaldığı yerden devam eder.
    let sign_out = body.get("sign_out").and_then(|value| value.as_bool()).unwrap_or(true);

    let mut engine = state.engine.lock().await;
    if let Some(client) = engine.client.as_ref() {
        if sign_out { let _ = client.sign_out().await; }
        client.disconnect();
    }
    engine.log(if sign_out {
        "Gateway kapatıldı; sürücü kaldırıldı, oturum kapatıldı"
    } else {
        "Gateway kapatıldı; sürücü kaldırıldı, oturum korundu"
    });
    let _ = std::process::Command::new("cmd")
        .args(["/c", "ping", "-n", "2", "127.0.0.1"])
        .creation_flags_hidden();
    // The HTTP answer must reach the caller before the process ends.
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        std::process::exit(0);
    });
    ok()
}

trait HiddenWindow {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}

impl HiddenWindow for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.creation_flags(0x08000000);
        self
    }
}
