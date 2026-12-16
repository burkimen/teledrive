use super::{auth_err, Engine};
use super::support::*;
use super::paths::*;
use super::transfer::{media_info, raw_media_info};
use crate::virtual_tree as vt;
use std::path::{Path, PathBuf};

use grammers_tl_types as tl;

impl Engine {
    pub async fn sync(&mut self) -> Result<(usize, usize), String> {
        self.connect().await?;
        let client = self.client.as_ref().unwrap();
        if !client.is_authorized().await.map_err(auth_err)? { return Err("Giriş yapılmadı".into()); }

        let manifest_path = self.local_dir.join(".teledrive_index.json");
        let manifest_raw = std::fs::read_to_string(&manifest_path).unwrap_or_default();
        // v2 manifest: isim -> {size, mtime_ms}. Eski düz isim listesi göç edilir;
        // zaten yüklenmiş dosyaların gereksizce tekrar yüklenmesi önlenir.
        let mut uploaded_names = parse_manifest(&manifest_raw, &self.local_dir);
        // Manifest kaybolmuş ama Telegram'da zaten dosyalar varsa (kullanıcı
        // önbellek klasörünü temizledi), bunları yüklenmiş say. Yoksa 200 MB'lık
        // arşiv baştan yüklenir ve Telegram'da ikinci kopya oluşur.
        if uploaded_names.is_empty() && !self.remote_index.is_empty() {
            for file in &self.remote_index {
                let path = self.local_dir.join(&file.path);
                if let Ok(metadata) = std::fs::metadata(&path) {
                    uploaded_names.insert(file.path.clone(), SyncEntry {
                        size: metadata.len(),
                        mtime_ms: super::paths::file_mtime_ms(&path),
                    });
                }
            }
            let _ = write_manifest(&self.local_dir, &uploaded_names);
        }

        let mut uploaded = 0usize;
        let mut changed = 0usize;
        let mut manifest_errors: Vec<String> = Vec::new();
        // Klasör ağacı recursive taranır; Telegram mesaj metninde sanal yol
        // etiketiyle taşınır (her dosya -> tek mesaj eşlemesi korunur).
        let entries = collect_tree_files(&self.local_dir);
        self.progress.reset(0, 0);
        for (name, p, size, mt) in entries {
            if let Some(prev) = uploaded_names.get(&name) {
                if !file_changed(prev, size, mt) { continue; }
                changed += 1;
            }
            // Yalnızca gerçekten yüklenecek dosya iş listesine girer.
            // Değişmeyen dosyaları sayaça katmak ilerlemeyi hiç bitirmezdi.
            self.progress.set_active(&name);
            self.progress.add_total(1, size);
            // Tek dosyanın hatası bütün turu düşürmemeli: adıyla kaydedilir,
            // sonraki dosyaya geçilir. Yoksa bir bozuk dosya senkronu kilitler.
            let up = match client.upload_file(&p).await {
                Ok(up) => up,
                Err(e) => { manifest_errors.push(format!("{}: {}", name, e)); continue; }
            };
            let caption = vt::encode_caption(&name, size, mt);
            if let Err(e) = client.send_message(tl::types::InputPeerSelf {},
                grammers_client::message::InputMessage::new().text(caption).file(up)).await {
                manifest_errors.push(format!("{}: {}", name, e));
                continue;
            }
            uploaded_names.insert(name.clone(), SyncEntry { size, mtime_ms: mt });
            // Çökme/kopma durumunda sonraki tur aynı dosyayı tekrar yüklemesin:
            // her başarılı yüklemeden sonra manifesti hemen yaz.
            if let Err(e) = write_manifest(&self.local_dir, &uploaded_names) {
                manifest_errors.push(format!("{}: {}", name, e));
            }
            uploaded += 1;
            self.progress.add_file();
            self.progress.add_bytes(size);
        }
        // uzak -> yerel
        let client = self.client.as_ref().unwrap();
        let peer = tl::types::InputPeerSelf {};
        let mut it = client.iter_messages(peer);
        let mut remote: Vec<(i32, String)> = Vec::new();
        // Telegram'da tutulan tek indeks mesajı: başka bilgisayar aynı oturumu
        // açtığında klasör ağacı buradan okunur. Bozuk mesaj ağacı bozmaz.
        let mut index_entries: Vec<vt::TreeFile> = Vec::new();
        let mut index_ids: Vec<i32> = Vec::new();
        let mut index_texts: Vec<String> = Vec::new();
        while let Some(msg) = it.next().await.map_err(|e| e.to_string())? {
            let text = msg.text().to_string();
            if let Some(items) = vt::parse_index(&text) {
                index_ids.push(msg.id());
                index_texts.push(text.clone());
                // Parçalı indeks: her parça ayrı dosya grubu taşır; hepsi birleştirilir.
                for f in items {
                    if !index_entries.iter().any(|x| x.path == f.path) { index_entries.push(f); }
                }
                continue;
            }
            if let Some(media) = msg.media() {
                if let Some((raw_name, _)) = media_info(&media) {
                    remote.push((msg.id(), vt::display_name(&text, &raw_name)));
                }
            }
            // Sabit 100'lük pencere, 100'den fazla dosyası olan arşivde
            // fazlasını görünmez yapıyordu; her senkronda farklı 14 dosya
            // indeksten düşüyordu. Tüm medya taranır.
            if remote.len() >= 5000 { break; }
        }
        // İndeks mesajındakidosyalar uzak listeye girmezse (ör. 100 mesajlık
        // pencere dışında kaldıysa) indirme listesine eklenir.
        for f in index_entries.iter().take(200) {
            if !remote.iter().any(|(id, _)| *id == f.id) {
                remote.push((f.id, f.path.clone()));
            }
        }
        // DİKKAT: indeks burada ATANMAZ. Tur ortasında yazmak, indeks mesajı
        // okunamadığında iyi indeksin üzerine boş liste yazıyordu; sonraki
        // hata da bunu diske kaydedince arşiv kullanıcı için sıfırlanıyordu.
        // Gerçek değer turun sonunda, yazma başarılıysa atanır.
        let mut owner: std::collections::HashMap<i32, String> = std::collections::HashMap::new();
        for (id, path) in &remote { owner.insert(*id, path.clone()); }
        let mut path_ids: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
        for (id, path) in &remote { path_ids.insert(path.clone(), *id); }
        for f in &index_entries { path_ids.entry(f.path.clone()).or_insert(f.id); }
        let mut downloaded = 0usize;
        let mut download_errors: Vec<String> = Vec::new();

        // 2 GB üzeri yüklemeler "ad.part000", "ad.part001" ... mesajlarına bolunur.
        // Parcalar burada tek dosyada birlestirilir; eksik parca varsa hiçbir şey
        // yazilmaz ve sonraki sync yeniden dener.
        let mut part_groups: std::collections::HashMap<String, Vec<(usize, i32)>> =
            std::collections::HashMap::new();
        for (id, name) in &remote {
            if let Some((base, idx)) = parse_part_name(name) {
                part_groups.entry(base.to_string()).or_default().push((idx, *id));
            }
        }
        let mut assembled: Vec<String> = Vec::new();
        let mut assembled_count = 0usize;
        for (raw_base, mut parts) in part_groups {
            parts.sort_by_key(|p| p.0);
            let indices: Vec<usize> = parts.iter().map(|p| p.0).collect();
            if !parts_are_contiguous(&indices) { continue; }
            let base = vt::normalize_rel(&raw_base).ok_or("Parça dosya yolu güvenli değil")?;
            let target = vt::safe_relative_target(&self.local_dir, &base)
                .ok_or("Parça hedefi kök dizinin dışında")?;
            if target.exists() {
                // Parçaların tek kopyası zaten yerinde: tek tek indirmeyelim.
                // Yine de manifeste kaydet; aksi halde sonraki sync bu dosyayı
                // "yüklenmemiş" sanıp Telegram'a ikinci bir kopya yükler.
                record_existing_synced(&self.local_dir, &base, &mut uploaded_names);
                assembled.push(base);
                continue;
            }
            let merged = download_tmp_path(&self.local_dir, &base);
            let mut ok = true;
            match std::fs::File::create(&merged) {
                Ok(mut out) => {
                    use std::io::{Read, Write};
                    for (idx, id) in &parts {
                        let part_name = format!("{}.p{:03}", base, idx);
                        let part_tmp = download_tmp_path(&self.local_dir, &part_name);
                        let mut it2 = client.iter_messages(tl::types::InputPeerSelf {})
                            .offset_id(message_offset(*id)).limit(1);
                        let got = match it2.next().await {
                            Ok(got) => got,
                            Err(e) => {
                                download_errors.push(format!("{} parça {}: {}", base, idx, e));
                                ok = false;
                                None
                            }
                        };
                        if let Some(msg) = got {
                            if !is_requested_message(*id, msg.id()) {
                                download_errors.push(format!("{} parça {}: mesaj bulunamadı", base, idx));
                                ok = false;
                            } else if let Some(media) = msg.media() {
                                if let Err(e) = crate::engine::retry_flood(|| client.download_media(&media, &part_tmp)).await {
                                    download_errors.push(format!("{} parça {}: {}", base, idx, e));
                                    ok = false;
                                } else {
                                    match std::fs::File::open(&part_tmp) {
                                        Ok(mut part_file) => {
                                            let mut buf = [0u8; 1024 * 1024];
                                            loop {
                                                match part_file.read(&mut buf) {
                                                    Ok(0) => break,
                                                    Ok(n) => {
                                                        if let Err(e) = out.write_all(&buf[..n]) {
                                                            download_errors.push(format!("{} birleştirme: {}", base, e));
                                                            ok = false;
                                                            break;
                                                        }
                                                    }
                                                    Err(e) => {
                                                        download_errors.push(format!("{} parça {}: {}", base, idx, e));
                                                        ok = false;
                                                        break;
                                                    }
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            download_errors.push(format!("{} parça {}: {}", base, idx, e));
                                            ok = false;
                                        }
                                    }
                                }
                            } else {
                                download_errors.push(format!("{} parça {}: dosya yok", base, idx));
                                ok = false;
                            }
                        }
                        discard_tmp(&part_tmp);
                        if !ok { break; }
                    }
                }
                Err(e) => {
                    download_errors.push(format!("{} birleştirme başlatılamadı: {}", base, e));
                    ok = false;
                }
            }
            if ok {
                match finalize_download(&merged, &target) {
                    Ok(()) => {
                        assembled.push(base.clone());
                        assembled_count += 1;
                        if let Ok(md) = std::fs::metadata(&target) {
                            uploaded_names.insert(base, SyncEntry {
                                size: md.len(), mtime_ms: file_mtime_ms(&target),
                            });
                        }
                    }
                    Err(e) => {
                        discard_tmp(&merged);
                        download_errors.push(format!("{} birleştirme: {}", raw_base, e));
                    }
                }
            } else {
                discard_tmp(&merged);
            }
        }
        for (id, name) in remote {
            // Birleştirilen dosyanın parçalarını ayrı dosya olarak indirmeyelim;
            // eksik parça grubu zaten yukarıda gerçek nedeniyle bildirildi.
            if assembled.contains(&name) || parse_part_name(&name).is_some() { continue; }
            let target = vt::safe_relative_target(&self.local_dir, &name)
                .ok_or("İndirme hedefi kök dizinin dışında")?;
            if !target.exists() {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let msg_id = id;
                // Ayni exclusive offset kurali: hedef mesajin id'si + 1.
                let mut it2 = client.iter_messages(tl::types::InputPeerSelf {}).offset_id(message_offset(msg_id)).limit(1);
                if let Some(msg) = it2.next().await.map_err(|e| e.to_string())? {
                    if !is_requested_message(msg_id, msg.id()) {
                        // Mesaj arada silinmişse dönen komşu mesajı aynı adla
                        // indirmeyiz; sonraki sync uzak listeyi yeniler.
                        continue;
                    }
                    if let Some(media) = msg.media() {
                        let expected = raw_media_info(&media)
                            .map(|(_, s)| s.max(0) as u64).unwrap_or(0);
                        self.progress.set_active(&name);
                        self.progress.add_total(1, expected);
                        let tmp = download_tmp_path(&self.local_dir, &name);
                        match crate::engine::retry_flood(|| client.download_media(&media, &tmp)).await {
                            Ok(()) => match finalize_download(&tmp, &target) {
                                Ok(()) => {
                                    downloaded += 1;
                                    if let Ok(md) = std::fs::metadata(&target) {
                                        uploaded_names.insert(name.clone(), SyncEntry { size: md.len(), mtime_ms: file_mtime_ms(&target) });
                                        // Boyut mesajdan okunamadıysa (0) bayt yüzdesi
                                        // hep "0%" kalıyordu; gerçek boyutla düzelt.
                                        if expected == 0 { self.progress.set_bytes_total(md.len()); }
                                        self.progress.add_bytes(md.len());
                                    }
                                    self.progress.add_file();
                                }
                                Err(e) => download_errors.push(format!("{}: {}", name, e)),
                            },
                            Err(e) => {
                                discard_tmp(&tmp);
                                // Yarim dosya hedefe yazilmadi; sonraki tur tekrar deneyebilir.
                                download_errors.push(format!("{}: {}", name, e));
                            }
                        }
                    }
                }
            }
        }
        // Manifesti download sonrasi yaz: uzaktan inen dosyalar da artik kayitli.
        if let Err(e) = write_manifest(&self.local_dir, &uploaded_names) {
            manifest_errors.push(format!("son yazım: {}", e));
        }
        // Sanal klasör ağacını Telegram'da tek indeks mesajı olarak tut.
        // Yeni mesaj yazılmadan eskisi silinmez: yazma hatasında son bilinen
        // ağaç korunur. İndeks de manifest gibi yalnızca gerçek başarıda güncellenir.
        // Kimlik çözümü iki kaynaktan: bu turda indirilenler ve önceki indeks.
        // Yalnız ilkine bakmak, o turda dokunulmayan her dosyayı id=0 yapıyor;
        // sonraki `retain(id > 0)` onları indeksten siliyordu. Her senkronda
        // index biraz daha küçülüyor, dosyalar Telegram'da dururken kayboluyordu.
        let previous_ids: std::collections::HashMap<&str, i32> = index_entries.iter()
            .filter(|file| file.id > 0)
            .map(|file| (file.path.as_str(), file.id))
            .collect();
        let mut all_files: Vec<vt::TreeFile> = uploaded_names.iter().map(|(path, e)| {
            let id = path_ids.get(path).copied()
                .or_else(|| previous_ids.get(path.as_str()).copied())
                .unwrap_or(0);
            vt::TreeFile { path: path.clone(), id, size: e.size, mtime_ms: e.mtime_ms }
        }).collect();
        for f in &index_entries {
            if !all_files.iter().any(|x| x.path == f.path) { all_files.push(f.clone()); }
        }
        // Kimliği çözülemeyen dosya indeksten ATILMAZ: T: listesinde adı ve
        // boyutuyla durur, sonraki senkronda kimliği çözülür. Atılırsa dosya
        // Telegram'da dururken kullanıcı için kayboluyordu.
        all_files.retain(|f| !f.path.is_empty());
        // Hayalet kayıt: aynı mesaj kimliği artık başka bir ad taşıyorsa eski
        // ad o mesaja ait değildir (yeniden adlandırma, düzenleme ya da eski
        // bir hatadan miras). Bunlar listede durursa dosya gibi görünür ama
        // karşılığı yoktur; her senkronda kayıtları büyütür.
        let before = all_files.len();
        all_files.retain(|f| match owner.get(&f.id) {
            Some(current) => current == &f.path,
            None => true,
        });
        let dropped = before - all_files.len();
        all_files.sort_by(|a, b| a.path.cmp(&b.path));
        // Büyük ağaç tek mesaja sığmaz (Telegram 4096 karakter); parçalara bölünür.
        let addressable: Vec<vt::TreeFile> = all_files.iter().filter(|f| f.id > 0).cloned().collect();
        let chunks = vt::index_chunks(&addressable);
        // İçerik aynıysa yeni mesaj yazılmaz. Her turda yeni indeks yazmak,
        // silme bir kez aksadığında yüzlerce kopyanın birikmesine yol açıyordu.
        let unchanged = chunks.len() == index_ids.len() && chunks == index_texts;
        let mut new_ids: Vec<i32> = Vec::new();
        let mut send_err: Option<String> = None;
        if unchanged {
            new_ids = index_ids.clone();
        } else {
            for c in &chunks {
                // "No workers running" bağlantı havuzunun anlık ölümüdür; bir kez
                // daha denemek turu kurtarır. Israrcıysa hata raporlanır.
                let mut attempt = 0;
                loop {
                    // FLOOD_WAIT: Telegram'ın istediği süre beklenir, tur düşmez.
                    match crate::engine::retry_flood(|| client.send_message(tl::types::InputPeerSelf {},
                        grammers_client::message::InputMessage::new().text(c.clone()))).await {
                        Ok(sent) => { new_ids.push(sent.id()); break; }
                        Err(e) if attempt < 2 && e.to_string().contains("No workers") => {
                            attempt += 1;
                            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                            let _ = e;
                        }
                        Err(e) => { send_err = Some(e.to_string()); break; }
                    }
                }
                if send_err.is_some() { break; }
            }
        }
        match send_err {
            None => {
                let old: Vec<i32> = index_ids.iter().copied().filter(|id| !new_ids.contains(id)).collect();
                let mut stuck = 0usize;
                for batch in old.chunks(100) {
                    if client.delete_messages(tl::types::InputPeerSelf {}, batch).await.is_err() {
                        stuck += batch.len();
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                }
                if old.len() > 100 || stuck > 0 {
                    self.log(format!("Eski indeks kopyaları silindi: {} (kalan: {})", old.len() - stuck, stuck));
                }
                self.remote_index = all_files;
                if unchanged {
                    self.log(format!("İndeks değişmedi ({} parça, {} dosya; taramada {} indeks mesajı, {} hayalet atıldı)", new_ids.len(), self.remote_index.len(), index_ids.len(), dropped));
                } else {
                    self.log(format!("İndeks {} parça olarak yazıldı ({} dosya; taramada {} indeks mesajı, {} hayalet atıldı)", new_ids.len(), self.remote_index.len(), index_ids.len(), dropped));
                }
            }
            Some(e) => manifest_errors.push(format!("Telegram indeks mesajı yazılamadı: {}", e)),
        }
        // Kismi basarisizlik sessizce "basarili" diye bildirilmesin; indirme ve
        // manifest hatalari gerçek nedenleriyle durum yanitinda gorunsun.
        if assembled_count > 0 {
            self.log(format!("{} parçalı dosya birleştirildi", assembled_count));
        }
        // Kalıcı hata defteri: sessizce kaybolan dosya bırakmıyoruz.
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0);
        let mut failures: Vec<crate::engine::support::Failure> = Vec::new();
        for line in manifest_errors.iter().chain(download_errors.iter()) {
            failures.push(crate::engine::support::Failure {
                path: crate::engine::support::failure_path(line),
                error: line.clone(),
                at_ms: now_ms,
            });
        }
        if failures.len() > 200 { failures.truncate(200); }
        self.failed = failures;
        crate::engine::support::save_failures(&self.app_dir, &self.failed);

        crate::engine::support::save_remote_index(&self.app_dir, &self.remote_index);

        self.last_sync_error = sync_error_summary(&manifest_errors, &download_errors);
        self.last_sync = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
        let (removed, _) = self.cleanup_cache();
        let note = match &self.last_sync_error {
            Some(e) => format!(", hatalar: {}", e),
            None => String::new(),
        };
        self.log(format!("Senkronizasyon bitti: {} yüklendi ({} değişen), {} indirildi, {} önbellek dosyası temizlendi{}", uploaded, changed, downloaded, removed, note));
        // Tur bitti: ilerleme şeridi kapanmalı. Burada sıfırlanmazsa arayüz
        // %100'de "Aktarım sürüyor" yazısını sonsuza kadar gösterir.
        self.progress.finish();
        Ok((uploaded, downloaded))
    }



}
