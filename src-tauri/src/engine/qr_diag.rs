//! QR giriş teşhisi.
//!
//! Telefon QR'ı okutup onayladığı hâlde oturum açılmıyorsa sorun iki yerde
//! olabilir: (a) sunucu bu uygulama kimliğini reddediyor, (b) ekrandaki token
//! ile motordaki token ayrışmış. Bu komut ikisini birbirinden ayırır.

use super::{Engine, ExportLoginToken, ImportLoginToken};
use super::support::*;

use grammers_tl_types as tl;

impl Engine {
    /// İnsan okur bir teşhis döker: token üretimi, gerçek token'ın onaysız
    /// ithali ve bilerek bozuk bir token'ın ithali.
    pub async fn qr_diagnose(&mut self) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap().clone();
        let mut lines: Vec<String> = Vec::new();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();

        let exported = client.invoke(&ExportLoginToken {
            api_id: 2040,
            api_hash: "b18441a1ff607e10a989891a5462e627".into(),
            except_ids: vec![],
        }).await;

        let token = match exported {
            Ok(tl::enums::auth::LoginToken::Token(t)) => {
                lines.push(format!("export: ok (kalan {} sn)", (t.expires as u64).saturating_sub(now)));
                t.token
            }
            Ok(tl::enums::auth::LoginToken::MigrateTo(_)) => {
                lines.push("export: migrate (farklı DC)".into());
                return Ok(lines.join("\n"));
            }
            Ok(tl::enums::auth::LoginToken::Success(_)) => {
                lines.push("export: zaten yetkili".into());
                return Ok(lines.join("\n"));
            }
            Err(error) => {
                lines.push(format!("export HATASI: {}", error));
                return Ok(lines.join("\n"));
            }
        };

        // Onaylanmadan ithal: sunucunun kimliği kabul edip etmediğini gösterir.
        match client.invoke(&ImportLoginToken { token: token.clone() }).await {
            Ok(_) => lines.push("import(onaysız): beklenmedik başarı".into()),
            Err(error) => lines.push(format!("import(onaysız): {}", error)),
        }

        // Bozuk token: API kimliği geçerliyse TOKEN_INVALID döner.
        match client.invoke(&ImportLoginToken { token: vec![1, 2, 3, 4] }).await {
            Ok(_) => lines.push("import(bozuk): beklenmedik başarı".into()),
            Err(error) => lines.push(format!("import(bozuk): {}", error)),
        }

        let _ = &self.session_path;
        Ok(lines.join("\n"))
    }
}
