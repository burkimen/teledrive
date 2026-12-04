use crate::virtual_tree as vt;
use super::{auth_err, support::*, paths::*};
use grammers_client::Client;
use std::path::PathBuf;

use std::sync::Arc;
use grammers_client::SenderPool;
use grammers_session::storages::SqliteSession;

pub(crate) fn new_cmd(name: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(name);
    command.creation_flags(0x08000000);
    command
}

/// Single owner of engine state. Every field is `pub` because the split
/// modules below implement `impl Engine` blocks in the same crate.
pub struct Engine {
    /// Son QR onay hatası; aynı hata tekrar tekrar log'lanmasın.
    pub qr_last_error: Option<String>,
    pub client: Option<grammers_client::Client>,
    pub session_path: PathBuf,
    pub local_dir: PathBuf,
    /// QR girişinde hesabın bulunduğu veri merkezi (Telegram bildirirse).
    pub login_dc: Option<i32>,
    pub qr_image: Option<String>,
    pub qr_token: Option<Vec<u8>>,
    pub qr_expires_at: Option<u64>,
    pub qr_generation: u64,
    /// Recent QR tokens: the user may have scanned an older code.
    pub qr_token_history: Vec<(u64, Vec<u8>)>,
    /// QR approved, waiting for the two-step password.
    pub qr_2fa_pending: bool,
    /// Telegram two-step verification hint.
    pub password_hint: Option<String>,
    pub cache_limit_gb: u64,
    pub sync_interval_min: u64,
    pub last_sync: Option<u64>,
    pub last_sync_error: Option<String>,
    pub phone_token: Option<grammers_client::client::LoginToken>,
    pub pending_auth: Option<grammers_client::SignInError>,
    pub progress: std::sync::Arc<crate::virtual_tree::TransferProgress>,
    pub remote_index: Vec<crate::virtual_tree::TreeFile>,
    pub log_dir: PathBuf,
    pub status: String,
    pub logs: Vec<String>,
    /// Kalıcı hata defteri.
    pub failed: Vec<crate::engine::support::Failure>,
    /// %APPDATA%\TeleDrive — kalıcı defterler burada.
    pub app_dir: PathBuf,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct FileInfo { pub id: i32, pub name: String, pub size: i64 }

impl Engine {
    pub fn new() -> Self {
        let appdata = std::env::var("APPDATA").map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("C:/Users/Burak/AppData/Roaming"));
        let dir = appdata.join("TeleDrive");
        let _ = std::fs::create_dir_all(&dir);
        let log_dir = dir.join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let local = PathBuf::from("C:/Users/Burak/TeleDriveVirtual");
        let _ = std::fs::create_dir_all(&local);
        Self {
            qr_last_error: None,
            client: None,
            session_path: dir.join("session.db"),
            local_dir: local,
            login_dc: None,
            qr_image: None,
            qr_token: None,
            qr_expires_at: None,
            qr_generation: 0,
            qr_token_history: Vec::new(),
            qr_2fa_pending: false,
            password_hint: None,
            cache_limit_gb: 10,
            sync_interval_min: 15,
            last_sync: None,
            last_sync_error: None,
            phone_token: None,
            pending_auth: None,
            progress: std::sync::Arc::new(vt::TransferProgress::new()),
            remote_index: crate::engine::support::load_remote_index(&dir),
            log_dir,
            status: "idle".into(),
            logs: vec!["TeleDrive motoru başlatıldı (Rust / grammers)".into()],
            failed: crate::engine::support::load_failures(&dir),
            app_dir: dir,
        }
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let t = chrono_like_time();
        let line = format!("[{}] {}", t, msg.into());
        self.logs.push(line.clone());
        if self.logs.len() > 300 { self.logs.remove(0); }
        // Kalıcı log: sorunları sonradan okuyabilmek için dosyaya da yaz.
        let day = file_day();
        let path = self.log_dir.join(format!("teledrive-{}.log", day));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            let _ = writeln!(f, "{}", line);
        }
    }

    pub async fn connect(&mut self) -> Result<(), String> {
        if self.client.is_some() { return Ok(()); }
        self.load_settings();
        let session = Arc::new(SqliteSession::open(&self.session_path).await
            .map_err(|e| format!("Oturum dosyası açılamadı: {}", e))?);
        // QR girişi hesabın DC'sinde tamamlanmak zorunda; token yalnız o
        // merkezde geçerli. Yönlendirme yapılmazsa her ithal AUTH_TOKEN_EXPIRED döner.
        if let Some(dc) = self.login_dc {
            use grammers_session::Session as _;
            let _ = session.set_home_dc_id(dc).await;
        }
        // Telegram cihaz listesinde tanınmak için kimlik bilgileri zorunlu;
        // boş bırakılırsa oturum "bilinmeyen cihaz" sayılır ve güvenlik uyarısı tetiklenir.
        let params = grammers_mtsender::ConnectionParams {
            device_model: "TeleDrive".to_string(),
            system_version: "Windows 11".to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            system_lang_code: "tr".to_string(),
            lang_code: "tr".to_string(),
            ..Default::default()
        };
        let pool = SenderPool::with_configuration(session, super::credentials::api_id(), params);
        let client = Client::new(pool.handle);
        tokio::spawn(pool.runner.run());
        self.client = Some(client);
        // Ok(false): gercekten giris yok. Err(_): ag hatasi, mevcut durumu bozma.
        match self.authorized().await {
            Ok(true) => self.status = "authorized".into(),
            Ok(false) => self.status = "needs_login".into(),
            Err(e) => self.log(e),
        }
        Ok(())
    }

    // Ok(false) = kesin yetkisiz; Err(_) = ağ/sunucu hatası.
    // unwrap_or(false) ağ hatasını "giriş yok" sanıp yanlış QR/şifre durumu üretir.
    async fn authorized(&self) -> Result<bool, String> {
        let client = self.client.as_ref().ok_or_else(|| "Telegram istemcisi hazır değil".to_string())?;
        client.is_authorized().await.map_err(auth_err)
    }

    pub fn mount(&mut self, letter: String) -> Result<(), String> {
        let drive = format!("{}:", letter.trim_end_matches(':'));
        let _ = new_cmd("subst").arg(&drive).arg("/d").output();
        let out = new_cmd("subst").arg(&drive).arg(&self.local_dir).output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).to_string()); }
        self.log(format!("Sürücü {} bağlandı", drive));
        Ok(())
    }

    pub fn unmount(&mut self, letter: String) -> Result<(), String> {
        let drive = format!("{}:", letter.trim_end_matches(':'));
        let _ = new_cmd("subst").arg(&drive).arg("/d").output();
        self.log(format!("Sürücü {} kaldırıldı", drive));
        Ok(())
    }
}

