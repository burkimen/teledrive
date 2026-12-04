//! Session routes: QR, phone, two-step password and sign-out.

use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use super::SharedState;

fn ok(value: Value) -> Json<Value> { Json(json!({ "ok": true, "value": value })) }
fn done() -> Json<Value> { Json(json!({ "ok": true })) }
fn fail(error: String) -> Json<Value> { Json(json!({ "ok": false, "error": error })) }

pub async fn qr_start(State(state): State<SharedState>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    match engine.qr_start().await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

pub async fn sessions(State(state): State<SharedState>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    match engine.sessions().await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

pub async fn qr_current(State(state): State<SharedState>) -> Json<Value> {
    let engine = state.engine.lock().await;
    ok(Value::String(engine.qr_current()))
}

pub async fn qr_confirm(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let generation = body.get("generation").and_then(|value| value.as_u64()).unwrap_or(0);
    let mut engine = state.engine.lock().await;
    match engine.qr_confirm(generation).await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

pub async fn phone_start(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let phone = body.get("phone").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.phone_start(phone).await { Ok(()) => done(), Err(error) => fail(error) }
}

pub async fn phone_confirm(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let code = body.get("code").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.phone_confirm(code).await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

pub async fn password_confirm(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let password = body.get("password").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.password_confirm(password).await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

/// Sign-out unmounts the drive first. An open file window makes Windows refuse
/// the unmount, and then the session must stay open rather than half closed.
pub async fn logout(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let mut engine = state.engine.lock().await;

    if let Ok(mut slot) = state.drive.lock() {
        if slot.take().is_some() {
            engine.log("Çıkış öncesi sanal sürücü kaldırıldı");
            let still = crate::system::mounted_letters();
            if !still.is_empty() {
                engine.log(format!("Sürücü hâlâ bağlı: {}", still.join(", ")));
                return fail(format!(
                    "{} sürücüsü kaldırılamadı. Bu sürücüde açık bir dosya veya klasör penceresi varsa kapatıp tekrar deneyin.",
                    still.join(", ")
                ));
            }
        }
    }

    if let Err(error) = engine.connect().await { return fail(error); }
    if let Some(client) = engine.client.as_ref() {
        let _ = client.sign_out().await;
        client.disconnect();
    }
    engine.client = None;
    engine.qr_token = None;
    engine.qr_expires_at = None;
    engine.status = "needs_login".into();
    engine.last_sync_error = None;
    if engine.session_path.exists() {
        if let Err(error) = std::fs::remove_file(&engine.session_path) {
            return fail(format!("Oturum dosyası silinemedi, çıkış doğrulanamadı: {}", error));
        }
    }
    engine.log("Kullanıcı çıkış yaptı, oturum dosyası silindi");
    done()
}
