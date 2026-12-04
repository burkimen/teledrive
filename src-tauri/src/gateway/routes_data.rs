//! Data routes: status, files, transfers, settings and cache.

use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};

use super::SharedState;
use crate::engine::FileInfo;

fn ok(value: Value) -> Json<Value> { Json(json!({ "ok": true, "value": value })) }
fn done() -> Json<Value> { Json(json!({ "ok": true })) }
fn fail(error: String) -> Json<Value> { Json(json!({ "ok": false, "error": error })) }

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_secs()
}

/// Common shape of the status answer, produced in one place so the error path
/// never misses a field.
pub fn status_payload(engine: &crate::engine::Engine, auth_check: &str) -> Value {
    json!({
        "identity": crate::engine::credentials::source(),
        "auth_check": auth_check,
        "authorized": auth_check == "authorized",
        "password_hint": engine.password_hint.clone(),
        "status": engine.status.clone(),
        "qr_active": engine.qr_token.is_some(),
        "logs": engine.logs,
        "local_dir": engine.local_dir.to_string_lossy(),
        "last_sync": engine.last_sync,
        "last_sync_error": engine.last_sync_error,
        "transfer": engine.progress.as_json(),
        "remote_index_count": engine.remote_index.len(),
        "storage_bytes": engine.remote_index.iter().map(|file| file.size).sum::<u64>(),
        "storage_files": engine.remote_index.len(),
        "failed": engine.failed,
        "failed_count": engine.failed.len(),
        "expires_in": match engine.qr_expires_at {
            Some(expires) => expires.saturating_sub(now_unix()),
            None => 0,
        },
    })
}

pub async fn status(State(state): State<SharedState>) -> Json<Value> {
    // Senkron sürerken motor kilidi doludur. Kilidi beklemek arayüzü kör
    // bırakıyordu: canlı ilerleme okunamıyor, şerit tur sonunda sıçrıyordu.
    // Meşgulse son bilinen durum taze sayaçlarla döner.
    let mut engine = match state.engine.try_lock() {
        Ok(guard) => guard,
        Err(_) => return Json(busy_payload(&state)),
    };
    let payload = status_body(&mut engine).await;
    *state.last_status.lock().unwrap_or_else(|e| e.into_inner()) = Some(payload.clone());
    Json(payload)
}

/// Motor meşgulken verilecek cevap: durum bayat olabilir, sayaçlar taze.
fn busy_payload(state: &SharedState) -> Value {
    let cached = state.last_status.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut payload = cached.unwrap_or_else(|| json!({ "authorized": true, "status": "syncing" }));
    payload["transfer"] = state.progress.as_json();
    payload["busy"] = json!(true);
    payload
}

async fn status_body(engine: &mut crate::engine::Engine) -> Value {
    if let Err(error) = engine.connect().await {
        let mut payload = status_payload(engine, "error");
        payload["status"] = json!("error");
        payload["error"] = json!(error);
        return payload;
    }

    let check = match engine.client.as_ref() {
        Some(client) => client.is_authorized().await.ok(),
        None => None,
    };
    let auth_check = match check {
        Some(true) => "authorized",
        Some(false) => "unauthorized",
        None => "error",
    };
    match check {
        Some(true) => {
            if engine.status != "authorized" {
                engine.status = "authorized".into();
                engine.log("Kalıcı oturum doğrulandı");
            }
        }
        Some(false) => {
            if engine.status == "authorized" {
                engine.status = "needs_login".into();
                engine.qr_token = None;
                engine.qr_expires_at = None;
                engine.log("Oturum uzaktan sonlandırıldı, yeniden bağlanma gerekli");
            }
        }
        None => { /* keep current state on a network error */ }
    }
    let mut payload = status_payload(engine, auth_check);
    payload["status"] = json!(engine.status);
    payload
}

pub async fn list_files(State(state): State<SharedState>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    match engine.list_files().await {
        Ok(files) => ok(serde_json::to_value::<Vec<FileInfo>>(files).unwrap_or(json!([]))),
        Err(error) => fail(error),
    }
}

pub async fn download(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let id = body.get("id").and_then(|value| value.as_i64()).unwrap_or(0) as i32;
    let name = body.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.download(id, name).await { Ok(path) => ok(Value::String(path)), Err(error) => fail(error) }
}

pub async fn upload(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let path = body.get("path").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.upload(path).await { Ok(value) => ok(Value::String(value)), Err(error) => fail(error) }
}

pub async fn delete_file(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let id = body.get("id").and_then(|value| value.as_i64()).unwrap_or(0) as i32;
    let name = body.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string();
    let mut engine = state.engine.lock().await;
    match engine.delete_file(id, name).await { Ok(()) => done(), Err(error) => fail(error) }
}

pub async fn sync_all(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    let result = engine.sync().await;
    // Hata da olsa ilerleme şeridi kapanmalı: yarım kalan tur, arayüzde
    // sonsuz "Aktarım sürüyor" olarak asılı kalmasın.
    engine.progress.finish();
    match result {
        Ok((uploaded, downloaded)) => Json(json!({
            "ok": true,
            "uploaded": uploaded,
            "downloaded": downloaded,
            "error": engine.last_sync_error,
        })),
        Err(error) => {
            engine.last_sync_error = Some(error.clone());
            engine.log(format!("Senkronizasyon hatası: {}", error));
            fail(error)
        }
    }
}

pub async fn get_settings(State(state): State<SharedState>) -> Json<Value> {
    let engine = state.engine.lock().await;
    let (used, count) = engine.cache_usage();
    Json(json!({
        "cache_limit_gb": engine.cache_limit_gb,
        "sync_interval_min": engine.sync_interval_min,
        "local_dir": engine.local_dir.to_string_lossy(),
        "cache_used_bytes": used,
        "cache_file_count": count,
        "autostart": crate::system::autostart_enabled(),
    }))
}

pub async fn set_settings(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    if let Some(value) = body.get("cache_limit_gb").and_then(|item| item.as_u64()) {
        engine.cache_limit_gb = crate::engine::clamp_cache_limit_gb(value);
    }
    if let Some(value) = body.get("sync_interval_min").and_then(|item| item.as_u64()) {
        engine.sync_interval_min = crate::engine::clamp_sync_interval_min(value);
    }
    let (gb, minutes) = (engine.cache_limit_gb, engine.sync_interval_min);
    engine.log(format!("Ayarlar güncellendi: önbellek {} GB, senkronizasyon {} dk", gb, minutes));
    match engine.save_settings() {
        Ok(()) => { let _ = engine.cleanup_cache(); done() }
        Err(error) => fail(error),
    }
}

pub async fn backup_settings(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let engine = state.engine.lock().await;
    match engine.backup_settings() {
        Ok(path) => ok(Value::String(path.to_string_lossy().to_string())),
        Err(error) => fail(error),
    }
}

pub async fn restore_settings(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    match engine.restore_settings() {
        Ok((cache, minutes)) => {
            engine.log(format!("Ayarlar yedekten geri yüklendi: {} GB, {} dk", cache, minutes));
            Json(json!({ "ok": true, "cache_limit_gb": cache, "sync_interval_min": minutes }))
        }
        Err(error) => fail(error),
    }
}

pub async fn cleanup_cache(State(state): State<SharedState>, Json(_body): Json<Value>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    let (removed, freed) = engine.cleanup_cache();
    Json(json!({ "ok": true, "removed": removed, "freed_bytes": freed }))
}

/// Hata defterini temizler: kullanıcı sorunları giderdikten sonra listeyi sıfırlar.
pub async fn clear_failures(State(state): State<SharedState>) -> Json<Value> {
    let mut engine = state.engine.lock().await;
    engine.failed.clear();
    crate::engine::support::save_failures(&engine.app_dir, &engine.failed);
    engine.log("Hata defteri temizlendi");
    Json(json!({ "ok": true }))
}

/// Telegram tarafındaki gerçek durum: kaç medya mesajı var, aynı isim kaç kez
/// yüklenmiş. Senkronizasyonun kopya üretip üretmediğini bu ölçer.
pub async fn diagnose(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(3000) as usize;
    let engine = state.engine.lock().await;
    let client = match engine.client.as_ref() {
        Some(client) => client,
        None => return Json(json!({ "error": "bağlı değil" })),
    };
    let mut iterator = client.iter_messages(grammers_tl_types::types::InputPeerSelf {});
    let mut media_total = 0usize;
    let mut scanned = 0usize;
    let mut names: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut index_messages = 0usize;
    let mut oldest_id = 0i32;
    while let Some(message) = iterator.next().await.ok().flatten() {
        scanned += 1;
        oldest_id = message.id();
        let text = message.text().to_string();
        if crate::virtual_tree::parse_index(&text).is_some() { index_messages += 1; continue; }
        if let Some(media) = message.media() {
            if let Some((raw, _)) = crate::engine::transfer::media_info(&media) {
                media_total += 1;
                *names.entry(raw).or_insert(0) += 1;
            }
        }
        if scanned >= limit { break; }
    }
    let mut worst: Vec<(String, usize)> = names.into_iter().filter(|(_, count)| *count > 1).collect();
    worst.sort_by(|a, b| b.1.cmp(&a.1));
    worst.truncate(10);
    Json(json!({
        "scanned": scanned,
        "media_messages": media_total,
        "index_messages": index_messages,
        "oldest_scanned_id": oldest_id,
        "duplicated_names": worst,
        "distinct_names": media_total - worst.iter().map(|(_, c)| c - 1).sum::<usize>(),
    }))
}

/// Aynı ada sahip medya mesajlarından yalnızca en yenisini bırakır.
/// Tek nüshalı dosyalara dokunmaz. `dry_run` ile önce ne silineceğini gösterir.
pub async fn cleanup_duplicates(State(state): State<SharedState>, Json(body): Json<Value>) -> Json<Value> {
    let dry_run = body.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(true);
    let engine = state.engine.lock().await;
    let client = match engine.client.as_ref() {
        Some(client) => client,
        None => return Json(json!({ "error": "bağlı değil" })),
    };
    let mut iterator = client.iter_messages(grammers_tl_types::types::InputPeerSelf {});
    let mut by_name: std::collections::HashMap<String, Vec<i32>> = std::collections::HashMap::new();
    while let Some(message) = iterator.next().await.ok().flatten() {
        if crate::virtual_tree::parse_index(&message.text().to_string()).is_some() { continue; }
        if let Some(media) = message.media() {
            if let Some((raw, _)) = crate::engine::transfer::media_info(&media) {
                by_name.entry(raw).or_default().push(message.id());
            }
        }
    }
    let mut doomed: Vec<i32> = Vec::new();
    let mut report: Vec<Value> = Vec::new();
    for (name, mut ids) in by_name {
        if ids.len() < 2 { continue; }
        ids.sort_unstable();
        let keep = *ids.last().unwrap();
        let extra: Vec<i32> = ids.into_iter().filter(|id| *id != keep).collect();
        report.push(json!({ "name": name, "keep": keep, "delete": extra.len() }));
        doomed.extend(extra);
    }
    report.sort_by(|a, b| b["delete"].as_u64().cmp(&a["delete"].as_u64()));
    if dry_run {
        return Json(json!({
            "dry_run": true,
            "duplicate_groups": report.len(),
            "would_delete": doomed.len(),
            "groups": report,
        }));
    }
    let mut deleted = 0usize;
    let mut failures = 0usize;
    for chunk in doomed.chunks(90) {
        match client.delete_messages(grammers_tl_types::types::InputPeerSelf {}, chunk).await {
            Ok(_) => deleted += chunk.len(),
            Err(_) => failures += chunk.len(),
        }
    }
    Json(json!({ "dry_run": false, "deleted": deleted, "failed": failures, "groups": report }))
}
