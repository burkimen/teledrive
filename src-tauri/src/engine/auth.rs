use super::{auth_err, Engine, ExportLoginToken, ImportLoginToken};
use super::support::*;
use super::paths::*;
use super::transfer::{media_info, raw_media_info};
use crate::virtual_tree as vt;
use std::path::{Path, PathBuf};

use grammers_tl_types as tl;
use std::time::Duration;

impl Engine {

    /// QR onaylandıktan sonra hesapta iki adımlı doğrulama varsa Telegram,
    /// oturum açmamış her isteğe `SESSION_PASSWORD_NEEDED` döner. İthal yanıtı
    /// hangi türde gelirse gelsin elimizdeki tek güvenilir sinyal budur;
    /// bu yüzden parola ekranı bu yoklamayla açılır.
    async fn qr_needs_password(client: &grammers_client::Client) -> bool {
        match client.invoke(&tl::functions::account::GetPassword {}).await {
            Ok(_) => false,
            Err(error) => error.to_string().contains("SESSION_PASSWORD_NEEDED"),
        }
    }

    /// 2FA durumuna geçer: ipucu alınır, QR kodu bırakılır, parola beklenir.
    async fn enter_password_wait(&mut self, client: &grammers_client::Client) -> String {
        self.qr_2fa_pending = true;
        if let Ok(pwd) = client.invoke(&tl::functions::account::GetPassword {}).await {
            if let tl::enums::account::Password::Password(info) = pwd {
                self.password_hint = info.hint.clone();
            }
        }
        self.qr_token = None;
        self.qr_token_history.clear();
        self.status = "password_needed".into();
        self.log("QR onaylandı; hesapta 2FA var, parola bekleniyor");
        "password_needed".into()
    }

    /// Arayüzün çağırdığı onay denemesi (sesli).
    /// Elde hazır QR varsa onu döndürür; yeni kod ÜRETMEZ. Arayüz açılışta
    /// bunu sorar, böylece "Yeni QR üret" düğmesine basmak gerekmez.
    pub fn qr_current(&self) -> String {
        match (&self.qr_image, self.qr_expires_at) {
            (Some(image), Some(expires)) => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                let left = expires.saturating_sub(now);
                if left == 0 || self.status != "waiting_scan" { return String::new(); }
                serde_json::json!({
                    "image": image,
                    "generation": self.qr_generation,
                    "expires_in": left,
                }).to_string()
            }
            _ => String::new(),
        }
    }

    pub async fn qr_confirm(&mut self, _generation: u64) -> Result<String, String> {
        self.qr_confirm_inner(false).await
    }

    /// Motorun kendi yoklaması: her iki saniyede bir sessizce denenir.
    /// Arayüz yoklamayı bıraksa bile onay yakalanır.
    pub async fn qr_tick(&mut self) {
        let _ = self.qr_confirm_inner(true).await;
    }

    async fn export_login_token(&self) -> Result<tl::enums::auth::LoginToken, String> {
        let client = self.client.as_ref().ok_or("İstemci hazır değil")?;
        client.invoke(&ExportLoginToken {
            api_id: super::credentials::api_id(),
            api_hash: super::credentials::api_hash(),
            except_ids: vec![],
        }).await.map_err(|e| format!("QR token alınamadı: {}", e))
    }

    pub async fn qr_start(&mut self) -> Result<String, String> {
        self.connect().await?;
        if self.client.as_ref().unwrap().is_authorized().await.map_err(auth_err)? {
            self.status = "authorized".into();
            return Ok("already".into());
        }

        let mut resp = self.export_login_token().await?;
        // Hesap başka bir veri merkezinde: token yalnız orada geçerli.
        // Bağlantı o merkeze taşınır, kod orada yeniden üretilir.
        if let tl::enums::auth::LoginToken::MigrateTo(m) = &resp {
            let dc = m.dc_id;
            self.log(format!("QR: hesap DC {} üzerinde, oraya geçiliyor", dc));
            self.login_dc = Some(dc);
            self.client = None;
            self.connect().await?;
            resp = self.export_login_token().await?;
        }

        let (token, expires) = match resp {
            tl::enums::auth::LoginToken::Token(t) => (t.token, t.expires as u64),
            tl::enums::auth::LoginToken::MigrateTo(m) => {
                return Err(format!("Hesap DC {} üzerinde ama geçiş tamamlanmadı", m.dc_id));
            }
            tl::enums::auth::LoginToken::Success(_) => {
                self.status = "authorized".into();
                return Ok("already".into());
            }
        };
        // auth.loginToken.expires bir Unix timestamp'tir (kalan sure degil).
        self.qr_expires_at = Some(expires);
        {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
            self.log(format!("QR token alındı: expires={}, şimdi={}, kalan={} sn", expires, now, expires.saturating_sub(now)));
        }
        let url = format!("tg://login?token={}", base64_url(&token));
        let png = make_qr_png(&url)?;
        self.qr_image = Some(format!("data:image/png;base64,{}", base64_std(&png)));
        // Telegram aynı token'ı tekrar döndürebilir; o zaman nesli artırma (spam önleme).
        let same = self.qr_token.as_ref().map(|t| t == &token).unwrap_or(false);
        if !same {
            self.qr_token_history.push((self.qr_generation, token.clone()));
            if self.qr_token_history.len() > 12 { self.qr_token_history.remove(0); }
        }
        self.qr_token = Some(token);
        if !same { self.qr_generation += 1; }
        self.status = "waiting_scan".into();
        let gen = self.qr_generation;
        let now2 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        if !same {
            // Token imzası log'a yazılır: ekrandaki QR ile motorun elindeki
            // kodun aynı olduğu ancak böyle kanıtlanabilir.
            let mark: String = self.qr_token.as_ref()
                .map(|t| t.iter().take(4).map(|b| format!("{:02x}", b)).collect::<Vec<_>>().join(""))
                .unwrap_or_default();
            self.log(format!("QR kodu #{} üretildi, kalan {} sn, imza {}", gen, expires.saturating_sub(now2), mark));
        }
        Ok(serde_json::json!({
            "image": format!("data:image/png;base64,{}", base64_std(&png)),
            "generation": gen,
            "expires_in": expires.saturating_sub(now2),
        }).to_string())
    }

    // Yalnızca yetki durumunu sorar. importLoginToken ASLA otomatik çağrılmaz —
    // aksi halde Telegram her çağrıyı hatalı giriş olarak kaydeder.
    pub async fn qr_check(&mut self) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        match client.is_authorized().await {
            Ok(true) => {
                self.status = "authorized".into();
                self.qr_token = None;
                self.qr_expires_at = None;
                Ok("authorized".into())
            }
            Ok(false) => Ok(self.status.clone()),
            Err(e) => Err(auth_err(e)),
        }
    }

    // Kullanıcı telefonundan QR'ı okuttuktan SONRA, yalnızca butonla bir kez çağrılır.
    async fn qr_confirm_inner(&mut self, silent: bool) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap().clone();
        if client.is_authorized().await.map_err(auth_err)? {
            self.status = "authorized".into();
            return Ok("authorized".into());
        }

        // Kullanıcı ekranda gördüğü QR'ı okutmuş olabilir; o QR birkaç nesil
        // eskisine ait olabilir. Onaylanan token hangisiyse bulmak için en
        // yeniden en eskiye doğru deniyoruz.
        let mut candidates: Vec<Vec<u8>> = Vec::new();
        if let Some(t) = self.qr_token.clone() { candidates.push(t); }
        for (_, t) in self.qr_token_history.iter().rev() {
            if !candidates.contains(t) { candidates.push(t.clone()); }
        }
        if candidates.is_empty() { return Ok("waiting_scan".into()); }

        let mut refusal: Option<String> = None;
        for (idx, token) in candidates.iter().enumerate() {
            match client.invoke(&ImportLoginToken { token: token.clone() }).await {
                Ok(tl::enums::auth::LoginToken::Success(_)) => {
                    self.log(format!("QR token kabul edildi (aday {})", idx));
                    if client.is_authorized().await.map_err(auth_err)? {
                        self.qr_token = None;
                        self.qr_token_history.clear();
                        self.qr_expires_at = None;
                        self.pending_auth = None;
                        self.status = "authorized".into();
                        self.log("QR onaylandı, gerçek oturum açıldı");
                        return Ok("authorized".into());
                    }
                    if Self::qr_needs_password(&client).await {
                        let outcome = self.enter_password_wait(&client).await;
                        return Ok(outcome);
                    }
                    self.status = "needs_login".into();
                    self.log("QR onaylandı fakat oturum açılmadı; telefon+kod akışı gerekli");
                    return Ok("2fa_phone_required".into());
                }
                Ok(_) => {}
                Err(e) => {
                    let m = e.to_string();
                    if refusal.is_none() { refusal = Some(m.clone()); }
                    if m.contains("SESSION_PASSWORD_NEEDED") {
                        // QR ONAYLANDI; yalnızca iki adımlı doğrulama parolası eksik.
                        self.qr_2fa_pending = true;
                        if let Ok(pwd) = client.invoke(&tl::functions::account::GetPassword {}).await {
                            if let tl::enums::account::Password::Password(info) = pwd {
                                self.password_hint = info.hint.clone();
                            }
                        }
                        self.qr_token = None;
                        self.qr_token_history.clear();
                        self.status = "password_needed".into();
                        self.log("QR onaylandı; hesapta 2FA var, parola bekleniyor");
                        return Ok("password_needed".into());
                    }
                    if !silent && !m.contains("AUTH_TOKEN_EXPIRED") && !m.contains("TOKEN_INVALID") {
                        self.log(format!("QR onay HATASI (aday {}): {}", idx, e));
                    }
                }
            }
        }
        // İthal yanıtı "onaylanmadı" görünse bile sunucu parola bekliyor olabilir.
        if Self::qr_needs_password(&client).await {
            let outcome = self.enter_password_wait(&client).await;
            return Ok(outcome);
        }
        self.status = "waiting_scan".into();
        // Sessiz yoklamada bile reddetme sebebi, yalnız DEĞİŞTİĞİNDE yazılır:
        // tekrar tekrar aynı satırı basmadan teşhis izi bırakır.
        if let Some(reason) = refusal {
            if self.qr_last_error.as_deref() != Some(reason.as_str()) {
                self.log(format!("QR onayı reddedildi: {}", reason));
                self.qr_last_error = Some(reason);
            }
        } else if !silent {
            self.log("QR henüz onaylanmadı — Telegram'da onayladıktan sonra tekrar deneyin");
        }
        Ok("waiting_scan".into())
    }

    /// Telegram'ın cihaz listesi: uygulamanın orada nasıl göründüğünü
    /// tahmin etmek yerine sunucudan okur.
    pub async fn sessions(&mut self) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().ok_or("İstemci hazır değil")?;
        let result = client.invoke(&tl::functions::account::GetAuthorizations {})
            .await.map_err(|e| format!("Cihaz listesi alınamadı: {}", e))?;
        let tl::enums::account::Authorizations::Authorizations(list) = result;
        let mut rows = Vec::new();
        for auth in list.authorizations {
            if let tl::enums::Authorization::Authorization(a) = auth {
                rows.push(serde_json::json!({
                    "current": a.current,
                    "device_model": a.device_model,
                    "platform": a.platform,
                    "system_version": a.system_version,
                    "app_name": a.app_name,
                    "app_version": a.app_version,
                }));
            }
        }
        Ok(serde_json::json!(rows).to_string())
    }

    pub async fn phone_start(&mut self, phone: String) -> Result<(), String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        if client.is_authorized().await.map_err(auth_err)? {
            self.status = "authorized".into();
            return Ok(());
        }
        let token = client.request_login_code(&phone, &super::credentials::api_hash())
            .await.map_err(|e| format!("Kod gonderilemedi: {}", e))?;
        self.phone_token = Some(token);
        self.status = "waiting_code".into();
        self.log("Telefon numarasina Telegram kodu gonderildi");
        Ok(())
    }

    pub async fn phone_confirm(&mut self, code: String) -> Result<String, String> {
        self.connect().await?;
        let token = self.phone_token.as_ref().ok_or("Once kod gonderin")?;
        let client = self.client.as_ref().unwrap();
        match client.sign_in(token, &code).await {
            Ok(_) => {
                self.phone_token = None;
                self.status = "authorized".into();
                self.log("Telefon kodu ile gercek oturum acildi");
                Ok("authorized".into())
            }
            Err(e @ grammers_client::SignInError::PasswordRequired(_)) => {
                self.pending_auth = Some(e);
                self.status = "password_needed".into();
                // Gizli soru/ipucu: kullanıcı 2FA'nın parola olduğunu hatırlasın.
                if let Ok(pwd) = client.invoke(&tl::functions::account::GetPassword {}).await {
                    if let tl::enums::account::Password::Password(info) = pwd {
                        self.password_hint = info.hint.clone();
                    }
                }
                self.log("2FA parolası bekleniyor (gizli soru varsa arayüzde gösterilir)");
                Ok("password_needed".into())
            }
            Err(grammers_client::SignInError::InvalidCode) => Err("Kod yanlis veya suresi dolmus".into()),
            Err(e) => Err(e.to_string()),
        }
    }


    /// QR akışı sonrası 2FA: Telegram'ın SRP parametreleriyle parola doğrulanır.
    async fn qr_2fa(&mut self, password: String) -> Result<String, String> {
        let client = self.client.as_ref().ok_or("İstemci hazır değil")?.clone();
        let pwd = client.invoke(&tl::functions::account::GetPassword {})
            .await.map_err(|e| format!("2FA bilgisi alınamadı: {}", e))?;
        let info = match pwd { tl::enums::account::Password::Password(p) => p };
        self.password_hint = info.hint.clone();
        let algo = info.current_algo.clone().ok_or("2FA algoritması yok")?;
        let (salt1, salt2, p_bytes, g) = match algo {
            tl::enums::PasswordKdfAlgo::Sha256Sha256Pbkdf2Hmacsha512iter100000Sha256ModPow(a) =>
                (a.salt1, a.salt2, a.p, a.g),
            _ => return Err("Desteklenmeyen 2FA algoritması".into()),
        };
        let g_b = info.srp_b.clone().ok_or("SRP parametresi (srp_b) yok")?;
        let a = info.secure_random.clone();
        let srp_id = info.srp_id.ok_or("SRP kimliği yok")?;
        let (m1, g_a) = grammers_crypto::two_factor_auth::calculate_2fa(
            &salt1, &salt2, &p_bytes, &g, g_b, a, password.as_bytes());
        let req = tl::functions::auth::CheckPassword {
            password: tl::enums::InputCheckPasswordSrp::Srp(tl::types::InputCheckPasswordSrp {
                srp_id, a: g_a.to_vec(), m1: m1.to_vec(),
            }),
        };
        match client.invoke(&req).await {
            Ok(_) => {
                self.qr_2fa_pending = false;
                self.status = "authorized".into();
                self.log("QR + 2FA: oturum açıldı");
                Ok("authorized".into())
            }
            Err(e) => {
                let m = e.to_string();
                self.log(format!("QR + 2FA parola reddedildi: {}", e));
                Err(format!("Parola doğrulanamadı ({}). Telegram'da kullandığınız iki adımlı doğrulama şifresini girin.", m))
            }
        }
    }

    pub async fn password_confirm(&mut self, password: String) -> Result<String, String> {
        if password.trim().is_empty() { return Err("Parola boş olamaz".into()); }
        self.connect().await?;
        if self.qr_2fa_pending {
            return self.qr_2fa(password).await;
        }
        let client = self.client.as_ref().unwrap().clone();

        let token = match self.pending_auth.take() {
            Some(grammers_client::SignInError::PasswordRequired(t)) => t,
            _ => return Err("2FA oturumu zaman aşımına uğradı. Telefon numaranızı girip kodu yeniden gönderin.".into()),
        };
        let len = password.chars().count();
        self.log(format!("2FA denemesi: {} karakterlik parola", len));
        match client.check_password(token, password.as_bytes()).await {
            Ok(_) => {
                self.status = "authorized".into();
                self.log("2FA şifresi doğrulandı, oturum açıldı");
                Ok("authorized".into())
            }
            Err(e) => {
                self.status = "needs_login".into();
                self.log(format!("2FA reddedildi: {}", e));
                Err(format!("Telegram parolayı kabul etmedi ({}).\n\nÖnemli: buraya Telegram HESAP ŞİFRENİZİ değil, 'İki Adımlı Doğrulama' şifrenizi girmelisiniz. Kodu yeniden gönderip tekrar deneyin.", e))
            }
        }
    }

}

/// Base64 without padding, as required by the tg:// login URL.
pub(crate) fn base64_url(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data)
}

pub(crate) fn base64_std(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(data)
}

/// Renders the tg:// login URL as a PNG data URI.
pub(crate) fn make_qr_png(url: &str) -> Result<Vec<u8>, String> {
    use image::Luma;
    use qrcode::QrCode;
    let code = QrCode::new(url.as_bytes()).map_err(|error| error.to_string())?;
    let image = code.render::<Luma<u8>>().min_dimensions(320, 320).build();
    let mut buffer = std::io::Cursor::new(Vec::new());
    image.write_to(&mut buffer, image::ImageFormat::Png).map_err(|error| error.to_string())?;
    Ok(buffer.into_inner())
}
