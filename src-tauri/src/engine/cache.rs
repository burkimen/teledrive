use super::{auth_err, Engine};
use super::support::*;
use super::paths::*;
use super::transfer::{media_info, raw_media_info};
use crate::virtual_tree as vt;
use std::path::{Path, PathBuf};

use grammers_tl_types as tl;

impl Engine {
    pub async fn delete_file(&mut self, id: i32, name: String) -> Result<(), String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        // Ağ hatasını "giriş yok" sanıp yerel dosyayı silmeyiz: hata gerçek nedeniyle döner.
        if !client.is_authorized().await.map_err(auth_err)? { return Err("Giriş yapılmadı".into()); }
        client.delete_messages(tl::types::InputPeerSelf {}, &[id]).await
            .map_err(|e| format!("Telegram'dan silinemedi: {}", e))?;
        // Aynı uzak-ad temizliği silmede de uygulanır: zararlı bir ad
        // yerel dizindeki başka bir dosyaya denk gelmesin.
        let name = vt::normalize_rel(&name).ok_or("Dosya yolu güvenli değil")?;
        let local = vt::safe_relative_target(&self.local_dir, &name)
            .ok_or("Silinecek dosya kök dizinin dışında")?;
        let _ = std::fs::remove_file(&local);
        // Yerel indeksten çıkar. Eski kod manifesti Vec<String> olarak okuyup
        // geri yazıyordu; bu, v2 {size, mtime_ms} kayıtlarını sessizce siliyordu.
        if let Err(e) = remove_manifest_entry(&self.local_dir, &name) {
            self.log(format!("Silinen dosya indeksten çıkarılamadı: {}", e));
        }
        self.log(format!("Silindi: {}", name));
        Ok(())
    }

    pub fn cache_usage(&self) -> (u64, usize) {
        let mut total = 0u64;
        let mut count = 0usize;
        // Alt klasörler de sayılır; yoksa 10 GB sınırı hiç uygulanmıyordu.
        let mut stack = vec![self.local_dir.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') { continue; }
                let path = entry.path();
                if path.is_dir() { stack.push(path); continue; }
                if let Ok(md) = entry.metadata() {
                    if md.is_file() { total += md.len(); count += 1; }
                }
            }
        }
        (total, count)
    }

    // 2 GB ustu yuklemelerde yarim kalan parcalar gecici dizinde birikir.
    // Yalnizca 1 saatten eski td_part_*.bin dosyalarini sileriz; aktif
    // yukleme Engine kiliti altinda oldugu icin karismaz.
    fn cleanup_stale_parts(&self) -> (usize, u64) {
        let cutoff = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(3600))
            .unwrap_or(std::time::UNIX_EPOCH);
        let mut removed = 0usize;
        let mut freed = 0u64;
        if let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !is_stale_temp_name(&name) { continue; }
                if let Ok(md) = e.metadata() {
                    if let Ok(mt) = md.modified() {
                        if mt < cutoff && std::fs::remove_file(e.path()).is_ok() {
                            removed += 1;
                            freed += md.len();
                        }
                    }
                }
            }
        }
        // Başarısız indirmelerin geride bıraktığı .tdpart dosyalari da aynı
        // kurala tabi: yarim dosya sonraki sync'te "var" sanilmaz, ayrica disk
        // doldurur. Aktif indirme Engine kilidi altinda oldugu icin çakışmaz.
        if let Ok(entries) = std::fs::read_dir(&self.local_dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !is_stale_temp_name(&name) { continue; }
                if let Ok(md) = e.metadata() {
                    if let Ok(mt) = md.modified() {
                        if mt < cutoff && std::fs::remove_file(e.path()).is_ok() {
                            removed += 1;
                            freed += md.len();
                        }
                    }
                }
            }
        }
        (removed, freed)
    }

    pub fn cleanup_cache(&mut self) -> (usize, u64) {
        let (mut removed, mut freed) = self.cleanup_stale_parts();
        let limit = self.cache_limit_gb.saturating_mul(1024 * 1024 * 1024);
        let (mut total, _) = self.cache_usage();
        if total <= limit {
            if removed > 0 { self.log(format!("Yarim kalan {} parça dosyası temizlendi", removed)); }
            return (removed, freed);
        }
        let mut items = cleanup_candidates(&self.local_dir);
        let (_, all_count) = self.cache_usage();
        let protected = all_count.saturating_sub(items.len());
        if protected > 0 { self.log(format!("{} senkronize edilmemis dosya korundu", protected)); }
        items.sort_by_key(|x| x.0); // en eski önce
        for (_, path, size) in items {
            if total <= limit { break; }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(size);
                freed += size;
                removed += 1;
            }
        }
        if removed > 0 { self.log(format!("Önbellek temizlendi: {} dosya, {:.1} GB", removed, freed as f64 / 1073741824.0)); }
        (removed, freed)
    }

    // Range/streaming okuma: videonun tamamı inmeden istenen bayt aralığı
    // Telegram'dan (upload.getFile, offset+limit) alınır. grammers'in kendi
    // DownloadIter'ı kullanılır; elle TL çağrısı yazılmaz.
    pub async fn download_range(&mut self, id: i32, name: String, offset: u64, length: u64) -> Result<Vec<u8>, String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        let mut it = client.iter_messages(tl::types::InputPeerSelf {}).offset_id(message_offset(id)).limit(1);
        let msg = it.next().await.map_err(|e| e.to_string())?.ok_or("Mesaj bulunamadı")?;
        if !is_requested_message(id, msg.id()) {
            return Err(format!("Mesaj {} bulunamadı (dönen: {})", id, msg.id()));
        }
        let media = msg.media().ok_or("Mesajda dosya yok")?;
        let (_, size_i64) = raw_media_info(&media).ok_or("Dosya boyutu bilinmiyor")?;
        let size = size_i64.max(0) as u64;
        let _ = vt::normalize_rel(&name).ok_or("Dosya yolu güvenli değil")?;
        const CHUNK: u64 = 4 * 1024;
        let blocks = vt::range_plan(offset, length, size, CHUNK);
        let mut out: Vec<u8> = Vec::new();
        for b in blocks {
            let blocks_to_skip = b.start / CHUNK;
            if blocks_to_skip > i32::MAX as u64 {
                return Err("Dosya çok büyük, range okuma desteklenmiyor".into());
            }
            let mut dl = client.iter_download(&media).chunk_size(CHUNK as i32).skip_chunks(blocks_to_skip as i32);
            let mut pos = b.start;
            while pos < b.end {
                let chunk = dl.next().await.map_err(|e| e.to_string())?.ok_or("Telegram veri bloğu eksik")?;
                let from = b.skip.saturating_sub(pos - b.start) as usize;
                if from < chunk.len() {
                    let take = (b.end - pos).min((chunk.len() - from) as u64) as usize;
                    out.extend_from_slice(&chunk[from..from + take]);
                }
                pos += chunk.len() as u64;
            }
        }
        if out.len() as u64 > length { out.truncate(length as usize); }
        self.progress.add_bytes(out.len() as u64);
        Ok(out)
    }

}
