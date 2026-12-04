use super::{auth_err, Engine, FileInfo};
use super::support::*;
use super::paths::*;
use crate::virtual_tree as vt;
use std::path::{Path, PathBuf};

use grammers_tl_types as tl;

impl Engine {
    pub async fn list_files(&mut self) -> Result<Vec<FileInfo>, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        if !client.is_authorized().await.map_err(auth_err)? { return Err("Telegram'a giriş yapılmadı".into()); }
        let peer = tl::types::InputPeerSelf {};
        let mut it = client.iter_messages(peer);
        let mut out = Vec::new();
        while let Some(msg) = it.next().await.map_err(|e| e.to_string())? {
            if let Some(media) = msg.media() {
                if let Some((raw_name, size)) = media_info(&media) {
                    let caption = msg.text().to_string();
                    let name = vt::display_name(&caption, &raw_name);
                    out.push(FileInfo { id: msg.id(), name, size });
                }
            }
            if out.len() >= 300 { break; }
        }
        Ok(out)
    }

    pub async fn upload(&mut self, path: String) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        if !client.is_authorized().await.map_err(auth_err)? { return Err("Giriş yapılmadı".into()); }
        let p = PathBuf::from(&path);
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("dosya").to_string();
        let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
        self.progress.reset(1, size);
        self.progress.set_active(&name);
        let peer = tl::types::InputPeerSelf {};
        if size <= 1_900_000_000 {
            let up = crate::engine::retry_flood(|| client.upload_file(&p)).await?;
            client.send_message(peer, grammers_client::message::InputMessage::new().text(name.clone()).file(up)).await
                .map_err(|e| e.to_string())?;
        } else {
            // 2 GB üzeri: 1.9 GB parçalara böl, her parçayı ayrı mesaj olarak yükle
            use std::io::Read;
            let mut f = std::fs::File::open(&p).map_err(|e| e.to_string())?;
            let mut buf = vec![0u8; 1_900_000_000];
            let mut idx = 0usize;
            loop {
                let n = f.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 { break; }
                let part = std::env::temp_dir().join(format!("td_part_{}_{}.bin", std::process::id(), idx));
                std::fs::write(&part, &buf[..n]).map_err(|e| e.to_string())?;
                let up = client.upload_file(&part).await.map_err(|e| e.to_string())?;
                let cap = format!("{}.part{:03}", name, idx);
                client.send_message(tl::types::InputPeerSelf {}, grammers_client::message::InputMessage::new().text(cap).file(up)).await
                    .map_err(|e| e.to_string())?;
                let _ = std::fs::remove_file(part);
                idx += 1;
            }
            self.log(format!("{} dosyası {} parçaya bölündü", name, idx));
        }
        self.progress.add_file();
        self.progress.add_bytes(size);
        self.progress.finish();
        self.log(format!("Yüklendi: {}", name));
        Ok(name)
    }

    pub async fn download(&mut self, id: i32, name: String) -> Result<String, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        let peer = tl::types::InputPeerSelf {};
        // grammers offset_id exclusive: id=N mesajini almak icin offset_id=N+1 gerekir.
        // Kaynak: grammers-client-0.12 messages.rs ("offset_id 132002, limit 1 => msg 132001").
        let mut it = client.iter_messages(peer).offset_id(message_offset(id)).limit(1);
        let msg = it.next().await.map_err(|e| e.to_string())?.ok_or("Mesaj bulunamadı")?;
        // offset_id exclusive: istenen mesaj arada silindiyse komşu mesaj döner.
        // Onu istenen adla kaydetmek kullanıcı verisini bozar; tam id şart.
        if !is_requested_message(id, msg.id()) {
            return Err(format!("Mesaj {} Telegram'da bulunamadı (dönen: {}); dosya indirilmedi.", id, msg.id()));
        }
        // Telegram mesaj metni uzaktan gelir; "..\\..\\x.exe" gibi bir ad
        // yerel dizinin dışına yazılmasın. Adı temizlemeden join etme.
        let name = vt::normalize_rel(&name).ok_or("Uzak dosya yolu güvenli değil")?;
        let target = vt::safe_relative_target(&self.local_dir, &name)
            .ok_or("İndirme hedefi kök dizinin dışında")?;
        // Toplam bayt mesajdan biliniyor; bilinmiyorsa indirme bitince
        // gerçek boyutla düzeltilir. `reset(1, 1)` yüzünden bayt yüzdesi
        // hep sıfır görünüyordu.
        let expected = msg.media().and_then(|media| raw_media_info(&media))
            .map(|(_, size)| size.max(0) as u64).unwrap_or(0);
        self.progress.reset(1, expected);
        self.progress.set_active(&name);
        // grammers dosyayi File::create ile truncate eder; ag koparsa yarim
        // dosya "tam" sanilir ve sonraki sync onu atlar. Once gizli gecici
        // dosyaya indir, yalnizca basariliysa hedefe atomik olarak tasI.
        let tmp = download_tmp_path(&self.local_dir, &name);
        if let Some(media) = msg.media() {
            if let Err(e) = crate::engine::retry_flood(|| client.download_media(&media, &tmp)).await {
                discard_tmp(&tmp);
                return Err(format!("İndirme başarısız, mevcut dosya korundu: {}", e));
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
            }
            finalize_download(&tmp, &target)?;
        } else { discard_tmp(&tmp); return Err("Mesajda dosya yok".into()); }
        let written = std::fs::metadata(&target).map(|meta| meta.len()).unwrap_or(0);
        self.progress.set_bytes_total(written);
        self.progress.add_bytes(written);
        self.progress.add_file();
        self.progress.finish();
        self.record_synced(&name);
        self.log(format!("İndirildi: {}", name));
        Ok(target.to_string_lossy().to_string())
    }


    // Telegram'dan inen dosyayi manifeste kaydet: sonraki sync aynı dosyayi
    // tekrar yukleyip ikinci bir mesaj olusturmasin; onbellek temizligi de onu
    // senkronize edilmemis sanip silmesin.
    fn record_synced(&mut self, name: &str) {
        let path = self.local_dir.join(name);
        if let Ok(md) = std::fs::metadata(&path) {
            if md.is_file() {
                let manifest_path = self.local_dir.join(".teledrive_index.json");
                let raw = std::fs::read_to_string(&manifest_path).unwrap_or_default();
                let mut m = parse_manifest(&raw, &self.local_dir);
                m.insert(name.to_string(), SyncEntry { size: md.len(), mtime_ms: file_mtime_ms(&path) });
                if let Err(e) = write_manifest(&self.local_dir, &m) {
                    self.log(format!("Manifest yazılamadı: {}", e));
                }
            }
        }
    }

}

/// Human name and size for a Telegram media item.
pub(crate) fn media_info(media: &grammers_client::media::Media) -> Option<(String, i64)> {
    match media {
        grammers_client::media::Media::Document(document) => {
            let name = document.name().unwrap_or("dosya").to_string();
            Some((name, document.size().unwrap_or(0) as i64))
        }
        grammers_client::media::Media::Photo(_) => {
            Some((format!("foto_{}.jpg", chrono_like_time()), 0))
        }
        _ => None,
    }
}

/// Raw document name without any normalisation, used for display only.
pub(crate) fn raw_media_info(media: &grammers_client::media::Media) -> Option<(String, i64)> {
    match media {
        grammers_client::media::Media::Document(document) => {
            Some((document.name().unwrap_or("").to_string(), document.size().unwrap_or(0) as i64))
        }
        _ => None,
    }
}
