// TeleDrive sanal klasör ağacı.
// Telegram'daki her dosya mesajının metni "__tdfile__:yol|boyut|mtime" taşır;
// ağacın tamamı tek bir "__teledrive_index__ ..." mesajında saklanır.
// Bu modül tamamen saf mantıktır: ağ/API çağrısı yapmaz, bu sayede gerçek
// oturum açmadan birim testiyle doğrulanabilir.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde_json::json;

pub const FILE_TAG: &str = "__tdfile__:";
pub const INDEX_TAG: &str = "__teledrive_index__";
const INDEX_VERSION: u32 = 1;
const MAX_PARTS: usize = 16;
const MAX_PART_LEN: usize = 120;
const MAX_PATH_LEN: usize = 240;

#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct TreeFile {
    pub path: String,
    pub id: i32,
    pub size: u64,
    pub mtime_ms: u64,
}

// Uzak yoldan gelen tek bir bileşeni Windows açısından güvenli hale getirir.
// '..', kök/mutlak yol ve aygıt adları reddedilir; kaçış yoktur.
fn clean_component(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > MAX_PART_LEN || s == ".." || s == "." {
        return None;
    }
    let cleaned: String = s
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(MAX_PART_LEN)
        .collect();
    let cleaned = cleaned.trim_end_matches(|c| c == ' ' || c == '.');
    if cleaned.is_empty() {
        return None;
    }
    let stem = cleaned.split('.').next().unwrap_or("").trim().to_uppercase();
    let b = stem.as_bytes();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (b.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && b[3].is_ascii_digit()
            && b[3] != b'0');
    Some(if reserved {
        format!("_{}", cleaned)
    } else {
        cleaned.to_string()
    })
}

pub fn normalize_rel(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('/') || s.starts_with('\\') || s.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for piece in s.split(['/', '\\']) {
        if piece.is_empty() || piece == "." {
            continue;
        }
        parts.push(clean_component(piece)?);
    }
    if parts.is_empty() || parts.len() > MAX_PARTS {
        return None;
    }
    let out = parts.join("/");
    if out.len() > MAX_PATH_LEN {
        None
    } else {
        Some(out)
    }
}

// Kök dizinin dışına çıkmayan gerçek hedef yolu üretir.
pub fn safe_relative_target(root: &Path, raw: &str) -> Option<PathBuf> {
    let rel = normalize_rel(raw)?;
    let mut p = root.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
    }
    if p.starts_with(root) {
        Some(p)
    } else {
        None
    }
}

pub fn encode_caption(path: &str, size: u64, mtime_ms: u64) -> String {
    format!("{}{}|{}|{}", FILE_TAG, path, size, mtime_ms)
}

// Yalnızca kendi biçimimizdeki, tam sayı alanlı mesajlar kabul edilir.
pub fn parse_caption(text: &str) -> Option<(String, u64, u64)> {
    let rest = text.strip_prefix(FILE_TAG)?;
    let mut rev = rest.rsplit('|');
    let mtime_ms = rev.next()?.parse::<u64>().ok()?;
    let size = rev.next()?.parse::<u64>().ok()?;
    let path = rev.next()?;
    if rev.next().is_some() {
        return None;
    }
    let clean = normalize_rel(path)?;
    if clean != path {
        return None;
    }
    Some((clean, size, mtime_ms))
}

// Eski mesajlarda etiket yoktur; düz dosya adı kök dizine ait sayılır.
pub fn display_name(caption: &str, fallback: &str) -> String {
    if let Some((path, _, _)) = parse_caption(caption) {
        return path;
    }
    if caption.trim().is_empty() {
        normalize_rel(fallback).unwrap_or_else(|| "dosya".into())
    } else {
        normalize_rel(caption).unwrap_or_else(|| "dosya".into())
    }
}

pub fn build_index_json(files: &[TreeFile]) -> String {
    let mut items = files.to_vec();
    items.sort_by(|a, b| a.path.cmp(&b.path));
    items.dedup_by(|a, b| a.path == b.path);
    let arr: Vec<_> = items
        .iter()
        .map(|f| json!({
            "path": f.path,
            "id": f.id,
            "size": f.size,
            "mtime_ms": f.mtime_ms,
        }))
        .collect();
    json!({
        "app": "TeleDrive",
        "kind": INDEX_TAG,
        "version": INDEX_VERSION,
        "files": arr,
    })
    .to_string()
}

pub fn index_caption(files: &[TreeFile]) -> String {
    format!("{} {}", INDEX_TAG, build_index_json(files))
}

// Telegram tek mesajda 4096 karakter kabul eder; büyük ağaç parçalanır.
// Her parça KENDİ BAŞINA geçerli bir indekstir, böylece bozuk bir parça
// diğerlerini geçersiz kılmaz.
pub fn index_chunks(files: &[TreeFile]) -> Vec<String> {
    const BUDGET: usize = 3400;
    let mut out: Vec<String> = Vec::new();
    let mut cur: Vec<TreeFile> = Vec::new();
    for f in files {
        cur.push(f.clone());
        if index_caption(&cur).chars().count() > BUDGET && cur.len() > 1 {
            cur.pop();
            out.push(index_caption(&cur));
            cur = vec![f.clone()];
        }
    }
    if !cur.is_empty() { out.push(index_caption(&cur)); }
    let n = out.len();
    out.into_iter().enumerate()
        .map(|(i, c)| format!("{} p:{}/{}", c, i + 1, n))
        .collect()
}

// Başka bilgisayardaki aynı oturumdan gelen indeks mesajı okunur.
// Bozuk/yabancı mesaj asla yerel ağacı sıfırlamaz: None döner.
pub fn parse_index(text: &str) -> Option<Vec<TreeFile>> {
    let raw = text.strip_prefix(INDEX_TAG)?.trim();
    // Parçalı indeks iki biçimde olabilir:
    //   eski: "__teledrive_index__ p:2/5 {json}"
    //   yeni: "__teledrive_index__ {json} p:2/5"
    // Yalnız eski biçim okunuyordu; yazıcının ürettiği mesajlar tanınmayınca
    // indeks hiç okunamıyor ve eski kopyalar silinmiyordu (yüzlerce birikti).
    let body = if let Some(rest) = raw.strip_prefix("p:") {
        rest.split_once(char::is_whitespace).map(|(_, j)| j.trim()).unwrap_or(rest)
    } else if let Some((head, tail)) = raw.rsplit_once(char::is_whitespace) {
        let tail = tail.trim();
        if tail.starts_with("p:") && tail.contains('/') { head.trim() } else { raw }
    } else {
        raw
    };
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    if v.get("app").and_then(|x| x.as_str()) != Some("TeleDrive") {
        return None;
    }
    if v.get("kind").and_then(|x| x.as_str()) != Some(INDEX_TAG) {
        return None;
    }
    if v.get("version").and_then(|x| x.as_u64()) != Some(INDEX_VERSION as u64) {
        return None;
    }
    let arr = v.get("files")?.as_array()?;
    if arr.len() > 5000 {
        return None;
    }
    let mut out: Vec<TreeFile> = Vec::with_capacity(arr.len());
    for item in arr {
        let raw_path = item.get("path")?.as_str()?;
        let path = normalize_rel(raw_path)?;
        if path != raw_path {
            return None;
        }
        let id = item.get("id")?.as_i64()?;
        if id <= 0 || id > i32::MAX as i64 {
            return None;
        }
        let size = item.get("size")?.as_u64()?;
        let mtime_ms = item.get("mtime_ms")?.as_u64()?;
        if out.iter().any(|f| f.path == path) {
            return None; // yinelenen yol: bozuk indeks
        }
        out.push(TreeFile { path, id: id as i32, size, mtime_ms });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Some(out)
}

// Yerel ve uzak ağaç birleştirilir. Çakışmada daha yeni mtime kazanır;
// eşitlikte büyük boyut, onda da yerel kayıt korunur (veri kaybı yok).
#[allow(dead_code)]
pub fn merge_index(local: &[TreeFile], remote: &[TreeFile]) -> Vec<TreeFile> {
    let mut map: BTreeMap<String, TreeFile> = BTreeMap::new();
    for f in local.iter().chain(remote.iter()) {
        let take = match map.get(&f.path) {
            None => true,
            Some(cur) => {
                f.mtime_ms > cur.mtime_ms || (f.mtime_ms == cur.mtime_ms && f.size > cur.size)
            }
        };
        if take {
            map.insert(f.path.clone(), f.clone());
        }
    }
    map.into_values().collect()
}

// Range okuma planı: istenen bayt aralığını Telegram bloklarına hizalar.
// skip, bloğun içinde okunmaya başlanacak ofset; need, gerçekten gereken bayt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeBlock {
    pub start: u64,
    pub end: u64,
    pub skip: u64,
    pub need: u64,
}

pub fn range_plan(offset: u64, length: u64, size: u64, block: u64) -> Vec<RangeBlock> {
    if block == 0 || length == 0 || offset >= size {
        return vec![];
    }
    let wanted_end = offset.saturating_add(length).min(size);
    let first = offset / block * block;
    let last = (wanted_end - 1) / block * block;
    let mut out = Vec::new();
    let mut start = first;
    while start <= last {
        let block_end = start.saturating_add(block).min(size);
        let from = offset.max(start);
        let need = wanted_end.min(block_end).saturating_sub(from);
        if need > 0 {
            out.push(RangeBlock { start, end: block_end, skip: from - start, need });
        }
        if block_end >= size || block_end <= start {
            break;
        }
        start = block_end;
    }
    out
}

// Gerçek transfer sayacı: dosya ve bayt tamamlanması yalnızca başarılı
// adımlarda artar. 0/0 veya taşma durumunda sahte %100 üretilmez.
#[derive(Default)]
pub struct TransferProgress {
    files_done: AtomicU64,
    files_total: AtomicU64,
    bytes_done: AtomicU64,
    bytes_total: AtomicU64,
    active: Mutex<String>,
    /// Transfer başlangıcı (unix ms); hız ve kalan süre bundan hesaplanır.
    started_at: AtomicU64,
}

impl TransferProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&self, files: u64, bytes: u64) {
        self.started_at.store(
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0),
            Ordering::SeqCst,
        );
        self.files_done.store(0, Ordering::SeqCst);
        self.files_total.store(files, Ordering::SeqCst);
        self.bytes_done.store(0, Ordering::SeqCst);
        self.bytes_total.store(bytes, Ordering::SeqCst);
        *self.active.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
    }

    /// Tur bitti: sayaçları sıfırla, aktif dosyayı temizle.
    ///
    /// Bu çağrı olmadan arayüz "Aktarım sürüyor" şeridini %100'de bırakır:
    /// iş bitmiş olsa da toplam sıfırdan büyük kaldığı için şerit açık kalır.
    pub fn finish(&self) {
        self.files_done.store(0, Ordering::SeqCst);
        self.files_total.store(0, Ordering::SeqCst);
        self.bytes_done.store(0, Ordering::SeqCst);
        self.bytes_total.store(0, Ordering::SeqCst);
        self.started_at.store(0, Ordering::SeqCst);
        *self.active.lock().unwrap_or_else(|e| e.into_inner()) = String::new();
    }

    /// Gerçek boyut sonradan öğrenildiğinde toplamı düzeltir.
    pub fn set_bytes_total(&self, bytes: u64) {
        self.bytes_total.store(bytes, Ordering::SeqCst);
    }

    pub fn set_active(&self, name: &str) {
        *self.active.lock().unwrap_or_else(|e| e.into_inner()) = name.to_string();
    }

    // Senkronizasyonda gerçek iş miktarı önceden bilinmez: değişmeyen yerel
    // dosyalar yüklenmez, uzaktan inecek dosyalar mesajlar okunduktan sonra
    // ortaya çıkar. Toplamı başta sabitlemek hiç bitmeyen ya da sahte %100
    // gösteren bir sayaç üretir; gerçek iş keşfedildikçe toplamı büyütürüz.
    pub fn add_total(&self, files: u64, bytes: u64) {
        self.files_total.fetch_add(files, Ordering::SeqCst);
        self.bytes_total.fetch_add(bytes, Ordering::SeqCst);
    }

    pub fn add_file(&self) {
        self.files_done.fetch_add(1, Ordering::SeqCst);
    }

    pub fn add_bytes(&self, n: u64) {
        self.bytes_done.fetch_add(n, Ordering::SeqCst);
    }

    pub fn file_percent(&self) -> u8 {
        percent(self.files_done.load(Ordering::SeqCst), self.files_total.load(Ordering::SeqCst))
    }

    pub fn byte_percent(&self) -> u8 {
        percent(self.bytes_done.load(Ordering::SeqCst), self.bytes_total.load(Ordering::SeqCst))
    }

    pub fn snapshot(&self) -> (u64, u64, u64, u64, String) {
        (
            self.files_done.load(Ordering::SeqCst),
            self.files_total.load(Ordering::SeqCst),
            self.bytes_done.load(Ordering::SeqCst),
            self.bytes_total.load(Ordering::SeqCst),
            self.active.lock().unwrap_or_else(|e| e.into_inner()).clone(),
        )
    }

    pub fn as_json(&self) -> serde_json::Value {
        let (done, total, bdone, btotal, active) = self.snapshot();
        json!({
            "files_done": done,
            "files_total": total,
            "bytes_done": bdone,
            "bytes_total": btotal,
            "active": active,
            "percent": self.file_percent(),
            "byte_percent": self.byte_percent(),
        })
    }
}

fn percent(done: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    ((done.min(total) * 100) / total).min(100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_roundtrip_and_rejection() {
        let c = encode_caption("belgeler/rapor.txt", 123, 456);
        assert_eq!(parse_caption(&c), Some(("belgeler/rapor.txt".into(), 123, 456)));
        assert_eq!(parse_caption("__tdfile__:../kaçak.txt|1|2"), None);
        assert_eq!(parse_caption("__tdfile__:a/b|1|2|3"), None);
        assert_eq!(parse_caption("__tdfile__:a|1|olmayan"), None);
        assert_eq!(parse_caption("düz dosya adı"), None);
    }

    #[test]
    fn virtual_path_cannot_escape_or_reach_devices() {
        assert_eq!(normalize_rel("a/b/c.txt"), Some("a/b/c.txt".into()));
        assert_eq!(normalize_rel("..\\..\\Windows\\system.ini"), None);
        assert_eq!(normalize_rel("C:/Windows/system.ini"), None);
        assert_eq!(normalize_rel("/kök/x"), None);
        assert_eq!(normalize_rel("a/../b"), None);
        assert_eq!(normalize_rel("a//b"), Some("a/b".into()));
        assert_eq!(normalize_rel("CON"), Some("_CON".into()));
        assert_eq!(normalize_rel("COM1"), Some("_COM1".into()));
        assert_eq!(normalize_rel("   "), None);
        let root = Path::new("C:/TeleDriveVirtual");
        assert_eq!(
            safe_relative_target(root, "a/b.txt"),
            Some(root.join("a").join("b.txt"))
        );
        assert_eq!(safe_relative_target(root, "..\\x"), None);
    }

    #[test]
    fn index_message_roundtrip() {
        let files = vec![
            TreeFile { path: "b/2.txt".into(), id: 2, size: 20, mtime_ms: 9 },
            TreeFile { path: "a/1.txt".into(), id: 1, size: 10, mtime_ms: 8 },
        ];
        let raw = index_caption(&files);
        assert!(raw.starts_with(INDEX_TAG));
        let parsed = parse_index(&raw).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].path, "a/1.txt");
        assert_eq!(parsed[1].id, 2);
        // Aynı ağaç her bilgisayarda aynı mesajı üretir (deterministik).
        assert_eq!(build_index_json(&files), build_index_json(&parsed));
    }

    #[test]
    fn corrupt_or_foreign_index_never_replaces_tree() {
        assert!(parse_index("merhaba").is_none());
        assert!(parse_index(format!("{} {{", INDEX_TAG).as_str()).is_none());
        let foreign = json!({"app":"BaskaUyg","kind":INDEX_TAG,"version":1,"files":[]}).to_string();
        assert!(parse_index(&format!("{} {}", INDEX_TAG, foreign)).is_none());
        let bad = json!({
            "app":"TeleDrive","kind":INDEX_TAG,"version":1,
            "files":[{"path":"../kaçak","id":1,"size":1,"mtime_ms":1}]
        }).to_string();
        assert!(parse_index(&format!("{} {}", INDEX_TAG, bad)).is_none());
        let dup = json!({
            "app":"TeleDrive","kind":INDEX_TAG,"version":1,
            "files":[
                {"path":"a","id":1,"size":1,"mtime_ms":1},
                {"path":"a","id":2,"size":1,"mtime_ms":1}
            ]
        }).to_string();
        assert!(parse_index(&format!("{} {}", INDEX_TAG, dup)).is_none());
    }

    #[test]
    fn merge_picks_newer_and_never_loses_local_file() {
        let local = vec![
            TreeFile { path: "a".into(), id: 1, size: 10, mtime_ms: 5 },
            TreeFile { path: "sadeceYerel".into(), id: 3, size: 1, mtime_ms: 1 },
        ];
        let remote = vec![
            TreeFile { path: "a".into(), id: 9, size: 12, mtime_ms: 6 },
            TreeFile { path: "sadeceUzak".into(), id: 4, size: 2, mtime_ms: 2 },
        ];
        let merged = merge_index(&local, &remote);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged.iter().find(|f| f.path == "a").unwrap().id, 9);
        assert!(merged.iter().any(|f| f.path == "sadeceYerel"));
        assert!(merged.iter().any(|f| f.path == "sadeceUzak"));
    }

    #[test]
    fn range_plan_covers_exact_requested_bytes() {
        let blocks = range_plan(700, 1000, 5000, 512);
        assert_eq!(blocks.first().unwrap().start, 512);
        assert_eq!(blocks.last().unwrap().end, 2048);
        assert_eq!(blocks.first().unwrap().skip, 188);
        let covered: u64 = blocks.iter().map(|b| b.need).sum();
        assert_eq!(covered, 1000);
        assert!(blocks.iter().all(|b| b.end - b.start <= 512));
        assert!(range_plan(10, 5, 5, 512).is_empty());
        assert!(range_plan(0, 0, 5, 512).is_empty());
        assert!(range_plan(0, 1, 0, 512).is_empty());
        assert!(range_plan(0, 1, 5, 0).is_empty());
    }

    #[test]
    fn range_plan_never_requests_past_end_of_file() {
        let blocks = range_plan(4000, 9000, 5000, 512);
        assert_eq!(blocks.last().unwrap().end, 5000);
        assert_eq!(blocks.iter().map(|b| b.need).sum::<u64>(), 1000);
    }

    #[test]
    fn progress_never_reports_fake_completion() {
        let p = TransferProgress::new();
        assert_eq!(p.file_percent(), 0);
        assert_eq!(p.byte_percent(), 0);
        p.reset(4, 200);
        assert_eq!(p.file_percent(), 0);
        p.add_file();
        p.add_bytes(100);
        assert_eq!(p.file_percent(), 25);
        assert_eq!(p.byte_percent(), 50);
        p.add_bytes(1000); // taşma: %100'den fazla gösterilmez
        assert_eq!(p.byte_percent(), 100);
        let j = p.as_json();
        assert_eq!(j["files_done"], 1);
        assert_eq!(j["percent"], 25);
    }

    #[test]
    fn totals_grow_with_real_work_only() {
        let p = TransferProgress::new();
        p.reset(0, 0);
        assert_eq!(p.file_percent(), 0);
        assert_eq!(p.byte_percent(), 0);
        // İki değişmiş yerel dosya keşfedildi; hiçbiri henüz yüklenmedi.
        p.add_total(2, 300);
        assert_eq!(p.file_percent(), 0, "keşfedilen iş tamamlanmış sayılamaz");
        p.add_file();
        p.add_bytes(100);
        assert_eq!(p.file_percent(), 50);
        assert_eq!(p.byte_percent(), 33);
        // Uzaktan bir dosya sonradan indirme listesine girdi.
        p.add_total(1, 100);
        assert_eq!(p.file_percent(), 33);
        assert_eq!(p.byte_percent(), 25);
        p.add_file();
        p.add_bytes(100);
        p.add_file();
        p.add_bytes(300); // gerçek bayt toplamı aşabilir, yüzde 100'ü geçmez
        assert_eq!(p.file_percent(), 100);
        assert_eq!(p.byte_percent(), 100);
        let j = p.as_json();
        assert_eq!(j["files_total"], 3);
        assert_eq!(j["bytes_total"], 400);
    }

    #[test]
    fn failed_transfer_never_reaches_fake_completion() {
        let p = TransferProgress::new();
        p.reset(0, 0);
        p.add_total(1, 50);
        p.set_active("bozuk.bin");
        // İndirme başarısız: ne dosya ne bayt tamamlandı olarak işaretlenir.
        assert_eq!(p.file_percent(), 0);
        assert_eq!(p.byte_percent(), 0);
        assert_eq!(p.as_json()["active"], "bozuk.bin");
    }

    #[test]
    fn progress_counters_are_thread_safe() {
        let p = std::sync::Arc::new(TransferProgress::new());
        p.reset(8, 8);
        let mut handles = Vec::new();
        for _ in 0..8 {
            let q = p.clone();
            handles.push(std::thread::spawn(move || {
                q.add_file();
                q.add_bytes(1);
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(p.file_percent(), 100);
        assert_eq!(p.byte_percent(), 100);
    }
    #[test]
    fn written_index_chunks_can_be_parsed_back() {
        let files: Vec<TreeFile> = (0..40)
            .map(|i| TreeFile {
                path: format!("klasor/dosya_{:03}.txt", i),
                id: 1000 + i,
                size: 10 + i as u64,
                mtime_ms: 1_700_000_000_000 + i as u64,
            })
            .collect();
        let chunks = index_chunks(&files);
        assert!(chunks.len() >= 1);
        let mut parsed_total = 0usize;
        for chunk in &chunks {
            let parsed = parse_index(chunk).expect("yazılan indeks parçası okunabilmeli");
            parsed_total += parsed.len();
        }
        assert_eq!(parsed_total, files.len(), "tüm dosyalar parçalardan geri gelmeli");
    }

    #[test]
    fn finished_transfer_leaves_nothing_in_flight() {
        let p = TransferProgress::new();
        p.reset(1, 100);
        p.set_active("a.txt");
        p.add_file();
        p.add_bytes(100);
        assert_eq!(p.as_json()["files_total"], 1);
        p.finish();
        let after = p.as_json();
        assert_eq!(after["files_total"], 0, "tur bittiğinde dosya toplamı sıfırlanmalı");
        assert_eq!(after["bytes_total"], 0, "bayt toplamı sıfırlanmalı");
        assert_eq!(after["active"], "", "aktif dosya adı temizlenmeli");
    }
}
