
fn autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .and_then(|k| k.get_value::<String, _>("TeleDrive"))
        .is_ok()
}


// konsol penceresi açmadan alt süreç çalıştır
fn new_cmd(name: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(name);
    c.creation_flags(0x08000000);
    c
}

pub mod engine;
mod virtual_tree;
pub mod winfsp_fs;

use engine::{Engine, FileInfo};
use tauri::{Manager, State};
use tokio::sync::Mutex;

pub struct AppState { pub engine: Mutex<Engine> }

#[tauri::command]
async fn status(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut e = state.engine.lock().await;
    // Her çağrıda kalıcı oturumu SQLite'dan yükle ve Telegram'dan gerçek yetkiyi sor.
    if let Err(err) = e.connect().await {
        // Ağ/oturum hatası kesin yetkisizlik değil: auth_check "error" bildirilir;
        // arayüz bunu "tekrar deneniyor" olarak gösterir, QR üretimini durdurur.
        let mut payload = status_payload(&e, "error");
        payload["status"] = serde_json::json!("error");
        payload["error"] = serde_json::json!(err);
        return Ok(payload);
    }
    // grammers: Ok(false) = kesin yetkisiz (HTTP 401); Err(_) = ag/sunucu hatasi.
    // Ag hatasini yetkisiz sanmak kalici oturumu gereksiz yere dusurur.
    let check = e.client.as_ref().unwrap().is_authorized().await;
    let auth_check = match &check {
        Ok(true) => "authorized",
        Ok(false) => "unauthorized",
        Err(_) => "error",
    };
    match check {
        Ok(true) => {
            if e.status != "authorized" {
                e.status = "authorized".into();
                e.log("Kalici oturum dogrulandi");
            }
        }
        Ok(false) => {
            if e.status == "authorized" {
                // Telefondan koparilma veya sunucu tarafinda sonlandirma
                e.status = "needs_login".into();
                e.qr_token = None;
                e.qr_expires_at = None;
                e.log("Oturum uzaktan sonlandirildi, yeniden baglanma gerekli");
            }
        }
        Err(_) => {
            // Dogrulama yapilamadi: mevcut durumu, oturumu ve QR tokenini koru.
        }
    }
    let mut payload = status_payload(&e, auth_check);
    payload["status"] = serde_json::json!(e.status);
    Ok(payload)
}

// Durum yanıtının ortak alanları. Tek noktadan üretildiği için hata yolunda da
// auth_check/qr_active/expires_in alanları eksik kalmıyor (birim testi var).
fn status_payload(e: &Engine, auth_check: &str) -> serde_json::Value {
    serde_json::json!({
        "auth_check": auth_check,
        "authorized": auth_check == "authorized",
        "password_hint": e.password_hint.clone(),
        "status": e.status.clone(),
        "qr_active": e.qr_token.is_some(),
        "logs": e.logs,
        "local_dir": e.local_dir.to_string_lossy(),
        "last_sync": e.last_sync,
        "last_sync_error": e.last_sync_error,
        "transfer": e.progress.as_json(),
        "remote_index_count": e.remote_index.len(),
        "expires_in": match e.qr_expires_at {
            Some(exp_unix) => exp_unix.saturating_sub(now_unix()),
            None => 0,
        },
    })
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_secs()
}




#[tauri::command]
async fn delete_file(state: State<'_, AppState>, id: i32, name: String) -> Result<(), String> {
    let mut e = state.engine.lock().await;
    e.delete_file(id, name).await
}

#[tauri::command]
async fn password_confirm(state: State<'_, AppState>, password: String) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.password_confirm(password).await
}

// Sürücü harfi WebView'den gelir; PowerShell komutuna girmeden önce tek harfe
// indirgenir. Aksi halde keyfi metin Test-Path komutuna enjekte edilebilir.
fn normalize_drive_letter(raw: &str) -> Result<String, String> {
    let l = raw.trim().trim_end_matches(':').to_uppercase();
    if l.len() == 1 && l.as_bytes()[0].is_ascii_uppercase() {
        Ok(l)
    } else {
        Err(format!("Geçersiz sürücü harfi: {:?}", raw))
    }
}

// Mount'u yapan sürecin içinde Path::exists() yanlış negative dönebilir.
// Sürücü her zaman ayrı bir Windows işleminden Test-Path ile sorgulanır;
// powershell çıkış kodu tek başına kanıt değil, stdout'ta gerçek "True" aranır.
// Test-Path yanıtı yalnızca gerçek metinden okunur. PowerShell başlatılamazsa
// veya beklenmeyen bir çıktı gelirse "sürücü yok" denmez; hata açıkça bildirilir.
fn parse_test_path(success: bool, stdout: &str, stderr: &str) -> Result<bool, String> {
    let text = stdout.trim();
    if !success {
        return Err(format!("Test-Path başarısız: {}", stderr.trim()));
    }
    if text.eq_ignore_ascii_case("True") { Ok(true) }
    else if text.eq_ignore_ascii_case("False") { Ok(false) }
    else { Err(format!("Test-Path beklenmeyen yanıt: {:?}", text)) }
}

fn test_path_probe(letter: &str) -> Result<bool, String> {
    let probe = format!("Test-Path '{}:\\'", letter);
    let out = new_cmd("powershell.exe")
        .args(["-NoProfile", "-Command", &probe])
        .output()
        .map_err(|e| format!("PowerShell başlatılamadı: {}", e))?;
    parse_test_path(out.status.success(), &String::from_utf8_lossy(&out.stdout),
        &String::from_utf8_lossy(&out.stderr))
}

fn test_path_is_true(letter: &str) -> bool {
    test_path_probe(letter).unwrap_or(false)
}

#[tauri::command]
async fn drive_status() -> Result<serde_json::Value, String> {
    let letters = ["T", "Z", "Y", "X", "W"];
    let mounted: Vec<String> = letters.iter()
        .filter(|l| std::path::Path::new(&format!("{}:\\", l)).exists())
        .map(|l| format!("{}:", l))
        .collect();
    Ok(serde_json::json!({ "mounted": mounted }))
}

#[tauri::command]
async fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE)
        .map_err(|e| e.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let value = format!("\"{}\"", exe.display());
        key.set_value("TeleDrive", &value).map_err(|e| e.to_string())?;
        // Yazma çağrısının başarılı dönmesi kanıt değil; kaydı gerçekten oku.
        if autostart_enabled() {
            Ok(())
        } else {
            Err("Registry kaydı yazıldı ama okunarak doğrulanamadı.".into())
        }
    } else {
        let _ = key.delete_value("TeleDrive");
        if autostart_enabled() {
            Err("Registry kaydı silindi ama hâlâ okunuyor.".into())
        } else {
            Ok(())
        }
    }
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let e = state.engine.lock().await;
    let (used, files) = e.cache_usage();
    Ok(serde_json::json!({
        "cache_limit_gb": e.cache_limit_gb,
        "sync_interval_min": e.sync_interval_min,
        "local_dir": e.local_dir.to_string_lossy(),
        "cache_used_bytes": used,
        "cache_file_count": files,
        "autostart": autostart_enabled(),
    }))
}

#[tauri::command]
async fn set_settings(state: State<'_, AppState>, cache_limit_gb: u64, sync_interval_min: u64) -> Result<(), String> {
    let mut e = state.engine.lock().await;
    e.cache_limit_gb = engine::clamp_cache_limit_gb(cache_limit_gb);
    e.sync_interval_min = engine::clamp_sync_interval_min(sync_interval_min);
    let (gb, mins) = (e.cache_limit_gb, e.sync_interval_min);
    e.log(format!("Ayarlar güncellendi: önbellek {} GB, senkronizasyon {} dk", gb, mins));
    e.save_settings()?;
    let _ = e.cleanup_cache();
    Ok(())
}

// Yedek yalnızca ayarları içerir; oturum dosyası (session.db) kopyalanmaz.
#[tauri::command]
async fn backup_settings(state: State<'_, AppState>) -> Result<String, String> {
    let e = state.engine.lock().await;
    e.backup_settings().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn restore_settings(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut e = state.engine.lock().await;
    let (cache, mins) = e.restore_settings()?;
    e.log(format!("Ayarlar yedekten geri yüklendi: önbellek {} GB, senkronizasyon {} dk", cache, mins));
    Ok(serde_json::json!({ "cache_limit_gb": cache, "sync_interval_min": mins }))
}

#[tauri::command]
async fn cleanup_cache(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut e = state.engine.lock().await;
    let (removed, freed) = e.cleanup_cache();
    Ok(serde_json::json!({"removed": removed, "freed_bytes": freed}))
}

#[tauri::command]
async fn winfsp_status() -> Result<serde_json::Value, String> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    // WinFsp 32-bit MSI registry'yi WOW6432Node altına yazar.
    let key = hklm.open_subkey(r"SOFTWARE\WOW6432Node\WinFsp")
        .or_else(|_| hklm.open_subkey(r"SOFTWARE\WinFsp")).ok();
    let dir: Option<String> = key.as_ref()
        .and_then(|k| k.get_value::<String, _>("InstallDir").ok());

    let dll = dir.as_ref().map(|d| std::path::Path::new(d).join(r"bin\winfsp-x64.dll").exists()).unwrap_or(false);
    let launcher = dir.as_ref().map(|d| std::path::Path::new(d).join(r"bin\launcher-x64.exe").exists()).unwrap_or(false);
    let svc = new_cmd("sc.exe").args(["query", "WinFsp.Launcher"])
        .output().ok().map(|o| {
            // sc query exit 0 brute: STATE satirini okumadan RUNNING demek sahte durumdur.
            o.status.success() && String::from_utf8_lossy(&o.stdout).to_uppercase().contains("RUNNING")
        }).unwrap_or(false);
    let installed = key.is_some() && dll && launcher;

    Ok(serde_json::json!({
        "installed": installed,
        "service_running": svc,
        "ready": installed && svc,
        "details": {
            "registry": key.is_some(),
            "driver_dll": dll,
            "launcher": launcher,
            "service": svc,
            "install_dir": dir.unwrap_or_default(),
        }
    }))
}

#[tauri::command]
async fn winfsp_install() -> Result<(), String> {
    // MSI'yı indir ve UAC ile yönetici olarak kur. Kullanıcı onayı zorunludur.
    let ps = r#"$m = Join-Path $env:TEMP 'winfsp-2.2.26323.msi'
Invoke-WebRequest -Uri 'https://github.com/winfsp/winfsp/releases/download/v2.2/winfsp-2.2.26323.msi' -OutFile $m
$p = Start-Process -FilePath msiexec.exe -ArgumentList ('/i "' + $m + '" /qn /norestart') -Verb RunAs -Wait -PassThru
Write-Output "MSI_EXIT=$($p.ExitCode)"
if ($p.ExitCode -ne 0) { exit $p.ExitCode }"#;
    let out = new_cmd("powershell.exe")
        .args(["-NoProfile", "-Command", ps])
        .output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let code = out.status.code().unwrap_or(-1);
        if code == 1619 {
            return Err("UAC onayı verilmedi (ERROR_INSTALL_CANCEL 1619); WinFsp kurulmadı.".into());
        }
        return Err(format!("WinFsp kurulumu başarısız (MSI kodu {}): {}", code, detail));
    }
    // Kurulum çıkış kodu tek başına kanıt değil; registry + DLL/launcher'ı yeniden sorgula.
    let probe = winfsp_status().await?;
    if probe.get("installed").and_then(|v| v.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        Err("Kurulum bitirdi ama WinFsp registry/DLL doğrulaması başarısız. UAC onayı verilmemiş olabilir.".into())
    }
}

#[tauri::command]
async fn logout(state: State<'_, AppState>) -> Result<(), String> {
    let mut e = state.engine.lock().await;

    // 1) SÜRÜCÜ ÖNCE GÜVENLE KALDIRILIR. Açık dosya varsa Windows kaldırmayı
    //    reddeder; o zaman oturum da kapatılmaz — yarım kalmış bir durum bırakmayız.
    if winfsp_fs::is_mounted() {
        winfsp_fs::unmount();
        e.log("Çıkış öncesi sanal sürücü kaldırıldı");
        // Kaldırma gerçekten oldu mu? Ayrı süreçten doğrula.
        let mut still = Vec::new();
        for l in ["T", "Z", "Y", "X", "W"] {
            if test_path_is_true(l) { still.push(format!("{}:", l)); }
        }
        if !still.is_empty() {
            e.log(format!("Sürücü hâlâ bağlı: {}", still.join(", ")));
            return Err(format!(
                "{} sürücüsü kaldırılamadı. Bu sürücüde açık bir dosya veya klasör penceresi varsa kapatıp tekrar deneyin.",
                still.join(", ")
            ));
        }
    }

    // 2) Telegram oturumu kapatılır.
    e.connect().await?;
    if let Some(client) = e.client.as_ref() {
        let _ = client.sign_out().await; // sunucu tarafındaki oturumu da kapat
        client.disconnect();             // eski oturumun arka plan yazmasını durdur
    }
    e.client = None;
    e.qr_token = None;
    e.qr_expires_at = None;
    e.status = "needs_login".into();
    e.last_sync_error = None;
    if e.session_path.exists() {
        std::fs::remove_file(&e.session_path)
            .map_err(|err| format!("Oturum dosyası silinemedi, çıkış doğrulanamadı: {}", err))?;
    }
    e.log("Kullanıcı çıkış yaptı, oturum dosyası silindi");
    Ok(())
}

#[tauri::command]
async fn qr_start(state: State<'_, AppState>) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.qr_start().await
}

#[tauri::command]
async fn qr_check(state: State<'_, AppState>) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.qr_check().await
}

#[tauri::command]
async fn qr_confirm(state: State<'_, AppState>, generation: u64) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.qr_confirm(generation).await
}

#[tauri::command]
async fn phone_start(state: State<'_, AppState>, phone: String) -> Result<(), String> {
    let mut e = state.engine.lock().await;
    e.phone_start(phone).await
}

#[tauri::command]
async fn phone_confirm(state: State<'_, AppState>, code: String) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.phone_confirm(code).await
}

#[tauri::command]
async fn list_files(state: State<'_, AppState>) -> Result<Vec<FileInfo>, String> {
    let mut e = state.engine.lock().await;
    e.list_files().await
}

#[tauri::command]
async fn upload(state: State<'_, AppState>, path: String) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.upload(path).await
}

#[tauri::command]
async fn download(state: State<'_, AppState>, id: i32, name: String) -> Result<String, String> {
    let mut e = state.engine.lock().await;
    e.download(id, name).await
}

// sync_all yanıtı kısmi hataları da taşır. Yalnızca uploaded/downloaded
// sayılarını döndürmek arayüzün "her şey tamam" demesine yol açıyordu.
fn sync_result_payload(uploaded: usize, downloaded: usize, error: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "uploaded": uploaded, "downloaded": downloaded, "error": error })
}

// Akıllı senkronizasyon: yerel klasörün parmak izi. Dosya eklendi/silindi/
// değişti mi sorusunu tek sayıda yanıtlar; arayüz bunu yoklayıp senkronizasyonu
// yalnızca gerçekten bir şey değiştiğinde tetikler.
#[tauri::command]
async fn local_fingerprint(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let e = state.engine.lock().await;
    let dir = e.local_dir.clone();
    drop(e);
    let mut count: u64 = 0;
    let mut bytes: u64 = 0;
    let mut newest: u64 = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Ok(md) = entry.metadata() {
                    count += 1;
                    bytes += md.len();
                    if let Ok(m) = md.modified() {
                        let secs = m.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                        if secs > newest { newest = secs; }
                    }
                }
            }
        }
    }
    Ok(serde_json::json!({
        "count": count,
        "bytes": bytes,
        "newest": newest,
        "dir": dir.to_string_lossy(),
    }))
}

#[tauri::command]
async fn sync_all(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut e = state.engine.lock().await;
    match e.sync().await {
        Ok((u, d)) => {
            // Motor kismi hatalari (indirme/manifest) zaten last_sync_error'a
            // yazdi; burada sessizce temizlemek gercek nedeni gizlerdi.
            Ok(sync_result_payload(u, d, e.last_sync_error.as_deref()))
        }
        Err(err) => {
            // Otomatik sync arayüzde sessiz yakalanıyordu; hatayı kalıcı duruma
            // yaz ki kullanıcı gerçek nedeni görebilsin (sahte "başarılı" yok).
            e.last_sync_error = Some(err.clone());
            e.log(format!("Senkronizasyon hatası: {}", err));
            Err(err)
        }
    }
}

#[tauri::command]
async fn mount(state: State<'_, AppState>, letter: String) -> Result<(), String> {
    let e = state.engine.lock().await;
    let probe = winfsp_status().await?;
    if !probe.get("ready").and_then(|v| v.as_bool()).unwrap_or(false) {
        return Err("WinFsp hazır değil: registry / DLL / launcher / servis doğrulaması başarısız. Önce sürücüyü kurun.".into());
    }
    // Eski subst bağlantısı varsa kaldır, sonra gerçek WinFsp sürücüsünü bağla.
    let letter = normalize_drive_letter(&letter)?;
    let drive = format!("{}:", letter);
    let _ = new_cmd("subst").arg(&drive).arg("/d").output();
    let root = e.local_dir.clone();
    winfsp_fs::mount(root, &letter)
}

#[tauri::command]
async fn unmount(state: State<'_, AppState>, letter: String) -> Result<(), String> {
    let _ = state;
    let letter = normalize_drive_letter(&letter)?;
    winfsp_fs::unmount();
    // unmount() çağrısının dönmesi tek başına kanıt değil: ayrı süreçten
    // Test-Path False dönene kadar bekle; dönmezse "kaldırıldı" deme.
    for _ in 0..30 {
        if !test_path_is_true(&letter) { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("{}: kaldırıldı ama Test-Path hâlâ True diyor; doğrulanamadı.", letter))
}

// Video/streaming için yalnızca istenen bayt aralığını döndürür.
// Tam dosya indirilmez; grammers upload.getFile offset+limit çağrısı kullanılır.
#[tauri::command]
async fn read_range(state: State<'_, AppState>, id: i32, name: String, offset: u64, length: u64) -> Result<String, String> {
    use base64::Engine;
    if length == 0 || length > 32 * 1024 * 1024 {
        return Err("İstenen aralık 0 veya 32 MB'dan büyük".into());
    }
    let mut e = state.engine.lock().await;
    let bytes = e.download_range(id, name, offset, length).await?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[tauri::command]
async fn open_folder(state: State<'_, AppState>) -> Result<(), String> {
    let e = state.engine.lock().await;
    opener::open(&e.local_dir).map_err(|x| x.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            use tauri::menu::{Menu, MenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
            let show = MenuItem::with_id(app, "show", "Pencereyi Göster", true, None::<&str>)?;
            let clean = MenuItem::with_id(app, "clean", "Önbelleği Temizle", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &clean, &quit])?;
            let mut builder = TrayIconBuilder::new().menu(&menu).tooltip("TeleDrive — Telegram Sanal Sürücü");
            // Logo doğrudan EXE'ye gömülür — ikon önbelleğine / bundle config'e bağımlı değil.
            if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png")) {
                builder = builder.icon(icon.clone());
                // Görev çubuğu EXE ikonunu değil pencere ikonunu kullanır.
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.set_icon(icon);
                }
            }
            builder
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        if let Some(w) = tray.app_handle().get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| {
                    match event.id().as_ref() {
                        "quit" => {
                            crate::winfsp_fs::unmount();
                            app.exit(0);
                        }
                        "clean" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                                let _ = w.eval("window.dispatchEvent(new CustomEvent('td-clean-cache'))");
                            }
                        }
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        _ => {}
                    }
                })
                .build(app)?;
            Ok(())
        })
        .manage(AppState { engine: Mutex::new(Engine::new()) })
        // Pencereyi kapatmak uygulamayı öldürmez: kabuk gizlenir, motor ve
        // sürücü çalışmaya devam eder. Gerçek çıkış tepsi menüsündendir.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            local_fingerprint,
            logout,status, qr_start, qr_check, qr_confirm, phone_start, phone_confirm, list_files, upload, download, sync_all, mount, unmount, open_folder, winfsp_status, winfsp_install, logout, delete_file, set_autostart, password_confirm, drive_status, get_settings, set_settings, backup_settings, restore_settings, cleanup_cache, read_range])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}



mod tests {
    use super::*;

    #[test]
    fn drive_letter_is_single_ascii_letter() {
        assert_eq!(normalize_drive_letter("t").unwrap(), "T");
        assert_eq!(normalize_drive_letter(" Z: ").unwrap(), "Z");
        assert!(normalize_drive_letter("").is_err());
        assert!(normalize_drive_letter("TT").is_err());
        assert!(normalize_drive_letter("T: || calc.exe").is_err());
    }

    #[test]
    fn test_path_output_is_parsed_without_false_negative() {
        assert_eq!(parse_test_path(true, "True\r\n", ""), Ok(true));
        assert_eq!(parse_test_path(true, "False\r\n", ""), Ok(false));
        assert!(parse_test_path(true, "TrueX\r\n", "").is_err());
        assert!(parse_test_path(false, "", "Access denied").is_err());
        assert!(parse_test_path(true, "", "").is_err());
    }

    #[test]
    fn sync_result_reports_partial_failures() {
        let ok = sync_result_payload(3, 2, None);
        assert_eq!(ok["uploaded"], 3);
        assert_eq!(ok["downloaded"], 2);
        assert!(ok["error"].is_null());

        let bad = sync_result_payload(3, 0, Some("1 dosya indirilemedi: timeout"));
        assert_eq!(bad["uploaded"], 3);
        assert_eq!(bad["downloaded"], 0);
        assert_eq!(bad["error"].as_str(), Some("1 dosya indirilemedi: timeout"));
    }

    #[test]
    fn status_payload_reports_network_error_and_qr_state() {
        let mut e = Engine::new();
        let err = status_payload(&e, "error");
        assert_eq!(err["auth_check"], "error");
        assert_eq!(err["qr_active"], false);
        assert_eq!(err["expires_in"], 0);
        assert!(err["last_sync_error"].is_null());

        let now = now_unix();
        e.qr_token = Some(vec![1, 2, 3]);
        e.qr_expires_at = Some(now + 42);
        e.last_sync = Some(now);
        let p = status_payload(&e, "unauthorized");
        assert_eq!(p["qr_active"], true);
        let left = p["expires_in"].as_u64().unwrap();
        assert!(left >= 40 && left <= 42, "expires must be a Unix timestamp delta, got {}", left);
        assert_eq!(p["last_sync"], now);
        assert!(p["last_sync_error"].is_null());

        e.last_sync_error = Some("ağ hatası".into());
        let failed = status_payload(&e, "authorized");
        assert_eq!(failed["last_sync_error"], "ağ hatası");
        assert_eq!(failed["last_sync"], now, "son başarılı eşitleme kayb edilmemeli");

        // Süresi dolmuş QR: sayaç negatife düşmez, 0 döner; arayüz qr_active
        // bayrağıyla yeni token isteyebilir.
        e.qr_expires_at = Some(now.saturating_sub(5));
        assert_eq!(status_payload(&e, "unauthorized")["expires_in"], 0);
    }
}
