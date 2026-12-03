use super::*;

mod tests {
    use super::*;

    #[test]
    fn manifest_v2_roundtrip_and_change_detection() {
        let mut m = std::collections::HashMap::new();
        m.insert("a.bin".to_string(), SyncEntry { size: 10, mtime_ms: 100 });
        let raw = serde_json::to_string(&m).unwrap();
        let parsed = parse_manifest(&raw, std::path::Path::new("."));
        let e = parsed.get("a.bin").unwrap();
        assert_eq!(*e, SyncEntry { size: 10, mtime_ms: 100 });
        assert!(!file_changed(e, 10, 100));
        assert!(file_changed(e, 11, 100));
        assert!(file_changed(e, 10, 101));
    }

    #[test]
    fn cleanup_candidates_skips_unsynced_files() {
        let dir = std::env::temp_dir().join(format!("td_cleanup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("synced.bin"), b"12345").unwrap();
        std::fs::write(dir.join("unsynced.bin"), b"abc").unwrap();
        let manifest = serde_json::json!({"synced.bin": {"size": 5, "mtime_ms": 0}}).to_string();
        std::fs::write(dir.join(".teledrive_index.json"), manifest).unwrap();
        let targets = cleanup_candidates(&dir);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].1.file_name().unwrap().to_string_lossy(), "synced.bin");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cleanup_candidates_accepts_legacy_manifest() {
        let dir = std::env::temp_dir().join(format!("td_cleanup_legacy_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.bin"), b"12345").unwrap();
        std::fs::write(dir.join("new.bin"), b"abc").unwrap();
        std::fs::write(dir.join(".teledrive_index.json"), r#"["old.bin"]"#).unwrap();
        let targets = cleanup_candidates(&dir);
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].1.file_name().unwrap().to_string_lossy(), "old.bin");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_write_is_atomic_and_readable() {
        let dir = std::env::temp_dir().join(format!("td_manifest_write_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(".teledrive_index.json"), r#"["old.bin"]"#);
        let mut m = std::collections::HashMap::new();
        m.insert("new.bin".to_string(), SyncEntry { size: 42, mtime_ms: 7 });
        write_manifest(&dir, &m).unwrap();
        assert!(!dir.join(".teledrive_index.json.tmp").exists());
        let raw = std::fs::read_to_string(dir.join(".teledrive_index.json")).unwrap();
        let parsed = parse_manifest(&raw, &dir);
        assert_eq!(parsed.get("new.bin"), Some(&SyncEntry { size: 42, mtime_ms: 7 }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_name_list_migrates_without_false_reupload() {
        let dir = std::env::temp_dir().join(format!("td_manifest_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.bin"), b"12345").unwrap();
        let parsed = parse_manifest(r#"["a.bin"]"#, &dir);
        let e = parsed.get("a.bin").unwrap();
        assert_eq!(e.size, 5);
        assert!(!file_changed(e, 5, file_mtime_ms(&dir.join("a.bin"))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_name_cannot_escape_local_dir() {
        assert_eq!(safe_remote_name(r"..\\..\\evil.exe"), "evil.exe");
        assert_eq!(safe_remote_name("C:/Windows/System32/x.dll"), "x.dll");
        assert_eq!(safe_remote_name(".."), "dosya");
        assert_eq!(safe_remote_name("   "), "dosya");
        assert_eq!(safe_remote_name("a<b>c:d\"e|f?g*h.txt"), "a_b_c_d_e_f_g_h.txt");
        let root = std::path::PathBuf::from("C:/Users/Burak/TeleDriveVirtual");
        let target = root.join(safe_remote_name("..\\..\\evil.exe"));
        assert!(target.starts_with(&root), "hedef yerel dizinin dışına çıkmasın: {}", target.display());
        assert!(safe_remote_name(&"a".repeat(300)).len() <= 180);
    }

    #[test]
    fn message_lookup_rejects_neighbor_message() {
        assert_eq!(message_offset(41), 42);
        assert_eq!(message_offset(i32::MAX), i32::MAX); // taşma yok
        assert!(is_requested_message(42, 42));
        assert!(!is_requested_message(42, 41), "silinen mesajın yerine eski mesaj gelmesin");
        assert!(!is_requested_message(42, 43), "silinen mesajın yerine yeni mesaj gelmesin");
    }

    #[test]
    fn delete_entry_preserves_v2_manifest_metadata() {
        let dir = std::env::temp_dir().join(format!("td_delete_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut m = std::collections::HashMap::new();
        m.insert("keep.bin".to_string(), SyncEntry { size: 77, mtime_ms: 12345 });
        m.insert("drop.bin".to_string(), SyncEntry { size: 88, mtime_ms: 67890 });
        write_manifest(&dir, &m).unwrap();
        remove_manifest_entry(&dir, "drop.bin").unwrap();
        let raw = std::fs::read_to_string(dir.join(".teledrive_index.json")).unwrap();
        let parsed = parse_manifest(&raw, &dir);
        assert!(!parsed.contains_key("drop.bin"));
        assert_eq!(parsed.get("keep.bin"), Some(&SyncEntry { size: 77, mtime_ms: 12345 }));
        assert!(!raw.trim_start().starts_with('['), "manifest v2 map biçimi korunmalı");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_read_from_disk_are_clamped() {
        let mut e = Engine::new();
        e.apply_settings(&serde_json::json!({"cache_limit_gb": 0, "sync_interval_min": 0}));
        assert_eq!(e.cache_limit_gb, 1, "0 GB sınırı tüm önbelleği siler");
        assert_eq!(e.sync_interval_min, 1);

        e.apply_settings(&serde_json::json!({"cache_limit_gb": 99999, "sync_interval_min": 99999}));
        assert_eq!(e.cache_limit_gb, 200);
        assert_eq!(e.sync_interval_min, 1440);

        e.apply_settings(&serde_json::json!({}));
        assert_eq!(e.cache_limit_gb, 10);
        assert_eq!(e.sync_interval_min, 15);

        // Negatif/yanlış tip değerler yoksayılır; güvenli varsayılan korunur.
        e.apply_settings(&serde_json::json!({"cache_limit_gb": -5, "sync_interval_min": "x"}));
        assert_eq!(e.cache_limit_gb, 10);
        assert_eq!(e.sync_interval_min, 15);
    }

    #[test]
    fn corrupt_manifest_is_restored_from_backup() {
        let dir = std::env::temp_dir().join(format!("td_manifest_backup_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let valid = serde_json::json!({"a.bin": {"size": 10, "mtime_ms": 99}}).to_string();
        std::fs::write(dir.join(".teledrive_index.json.bak"), &valid).unwrap();
        std::fs::write(dir.join(".teledrive_index.json"), "{bozuk").unwrap();

        let raw = std::fs::read_to_string(dir.join(".teledrive_index.json")).unwrap();
        let parsed = parse_manifest(&raw, &dir);
        assert_eq!(parsed.get("a.bin"), Some(&SyncEntry { size: 10, mtime_ms: 99 }));
        let fixed = std::fs::read_to_string(dir.join(".teledrive_index.json")).unwrap();
        assert!(parse_manifest_strict(&fixed, &dir).is_some(), "birincil dosya geçerli biçime dönmeli");
        assert!(!dir.join(".teledrive_index.json.tmp").exists(), "geçici dosya kalmamalı");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_manifest_keeps_previous_valid_version_as_backup() {
        let dir = std::env::temp_dir().join(format!("td_manifest_bakwrite_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut first = std::collections::HashMap::new();
        first.insert("first.bin".to_string(), SyncEntry { size: 1, mtime_ms: 2 });
        write_manifest(&dir, &first).unwrap();
        assert!(!dir.join(".teledrive_index.json.bak").exists(), "ilk yazımda yedek yok");

        let mut second = std::collections::HashMap::new();
        second.insert("second.bin".to_string(), SyncEntry { size: 3, mtime_ms: 4 });
        write_manifest(&dir, &second).unwrap();
        let bak = std::fs::read_to_string(dir.join(".teledrive_index.json.bak")).unwrap();
        let bak_map = parse_manifest_strict(&bak, &dir).unwrap();
        assert_eq!(bak_map.get("first.bin"), Some(&SyncEntry { size: 1, mtime_ms: 2 }));
        assert!(!bak_map.contains_key("second.bin"), "yedek önceki sürüm olmalı");
        let cur = std::fs::read_to_string(dir.join(".teledrive_index.json")).unwrap();
        assert!(parse_manifest_strict(&cur, &dir).unwrap().contains_key("second.bin"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_backup_is_not_promoted_to_entries() {
        let dir = std::env::temp_dir().join(format!("td_manifest_bad_bak_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".teledrive_index.json.bak"), "yine bozuk").unwrap();
        assert!(parse_manifest("bozuk", &dir).is_empty());
        assert!(parse_manifest("", &dir).is_empty());
        assert!(parse_manifest_strict("[]", &dir).unwrap().is_empty(), "boş dizi geçerli manifest");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_download_never_overwrites_target_before_completion() {
        let dir = std::env::temp_dir().join(format!("td_atomic_dl_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("rapor.bin");
        let tmp = download_tmp_path(&dir, "rapor.bin");
        std::fs::write(&target, b"eski saglam icerik").unwrap();

        // Ag kopmasi: gecici dosya yok -> mevcut dosya dokunulmaz.
        assert!(finalize_download(&tmp, &target).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"eski saglam icerik");

        // Tamamlanan indirme -> eski dosya yerini alir, gecici kalmaz.
        std::fs::write(&tmp, b"yeni tam icerik").unwrap();
        finalize_download(&tmp, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"yeni tam icerik");
        assert!(!tmp.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_temp_file_is_hidden_and_unique() {
        let dir = std::path::Path::new("C:/Users/Burak/TeleDriveVirtual");
        let a = download_tmp_path(dir, "x.bin");
        let b = download_tmp_path(dir, "x.bin");
        assert_ne!(a, b);
        assert_eq!(a.parent(), Some(dir));
        assert!(a.file_name().unwrap().to_string_lossy().starts_with('.'));
        assert!(a.to_string_lossy().ends_with(".tdpart"));
    }

    #[test]
    fn windows_reserved_device_names_are_escaped() {
        assert_eq!(safe_remote_name("con"), "_con");
        assert_eq!(safe_remote_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_remote_name("nul"), "_nul");
        assert_eq!(safe_remote_name("COM1"), "_COM1");
        assert_eq!(safe_remote_name("lpt9.log"), "_lpt9.log");
        assert_eq!(safe_remote_name("COM0"), "COM0");
        assert_eq!(safe_remote_name("rapor.pdf"), "rapor.pdf");
        assert_eq!(safe_remote_name("..\\..\\aux"), "_aux");
    }

    #[test]
    fn part_names_are_parsed_without_touching_regular_files() {
        assert_eq!(parse_part_name("film.mkv.part000"), Some(("film.mkv", 0)));
        assert_eq!(parse_part_name("film.mkv.part001"), Some(("film.mkv", 1)));
        assert_eq!(parse_part_name("film.mkv.part1"), None);
        assert_eq!(parse_part_name("film.mkv.part0000"), None);
        assert_eq!(parse_part_name("notlar.txt"), None);
        assert_eq!(parse_part_name(".part000"), None);
    }

    #[test]
    fn incomplete_or_gapped_parts_are_never_assembled() {
        assert!(parts_are_contiguous(&[0, 1, 2]));
        assert!(!parts_are_contiguous(&[1, 2]));
        assert!(!parts_are_contiguous(&[0, 2]));
        assert!(!parts_are_contiguous(&[0]));
        assert!(!parts_are_contiguous(&[]));
    }

    #[test]
    fn stale_temp_names_cover_downloads_and_upload_chunks() {
        assert!(is_stale_temp_name("rapor.pdf.123.456.tdpart"));
        assert!(is_stale_temp_name("td_part_123_0.bin"));
        assert!(!is_stale_temp_name("rapor.pdf"));
        assert!(!is_stale_temp_name(".teledrive_index.json.tmp"));
    }

    #[test]
    fn sync_summary_reports_real_partial_failures() {
        assert_eq!(sync_error_summary(&[], &[]), None);
        let e = sync_error_summary(&["disk dolu".into()], &["a.bin: timeout".into()]).unwrap();
        assert!(e.contains("1 dosya indirilemedi"));
        assert!(e.contains("a.bin: timeout"));
        assert!(e.contains("Manifest güncellenemedi: disk dolu"));
    }

    fn test_dir(tag: &str) -> std::path::PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir = std::env::temp_dir().join(format!("td_test_{}_{}_{}", std::process::id(), tag, stamp));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finalize_download_replaces_target_and_leaves_no_backup() {
        let dir = test_dir("finalize");
        let target = dir.join("rapor.pdf");
        let tmp = dir.join(".rapor.pdf.tdpart");
        std::fs::write(&target, b"eski").unwrap();
        std::fs::write(&tmp, b"yeni").unwrap();
        assert!(finalize_download(&tmp, &target).is_ok());
        assert_eq!(std::fs::read(&target).unwrap(), b"yeni");
        assert!(!tmp.exists());
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tdold")).collect();
        assert!(leftovers.is_empty(), "başarılı değişimde yedek kalmamalı");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finalize_download_missing_temp_never_touches_existing_target() {
        let dir = test_dir("missingtmp");
        let target = dir.join("rapor.pdf");
        let tmp = dir.join(".rapor.pdf.tdpart");
        std::fs::write(&target, b"eski").unwrap();
        assert!(finalize_download(&tmp, &target).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"eski", "mevcut dosya korunmalı");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_assembled_file_is_recorded_in_manifest() {
        let dir = test_dir("assembled");
        let file = dir.join("buyuk.iso");
        std::fs::write(&file, b"01234").unwrap();
        let mut entries = std::collections::HashMap::new();
        record_existing_synced(&dir, "buyuk.iso", &mut entries);
        let e = entries.get("buyuk.iso").expect("birleştirilmiş dosya manifeste girmeli");
        assert_eq!(e.size, 5);
        assert_eq!(e.mtime_ms, file_mtime_ms(&file));
        assert!(entries.get("yok.iso").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_backup_roundtrip_and_corrupt_rejection() {
        let dir = test_dir("backup");
        let files = dir.join("files");
        std::fs::create_dir_all(&files).unwrap();
        let mut e = Engine::new();
        e.session_path = dir.join("session.db");
        e.local_dir = files.clone();
        e.cache_limit_gb = 7;
        e.sync_interval_min = 42;
        let path = e.backup_settings().expect("yedek yazılmalı");
        assert_eq!(path, dir.join(SETTINGS_BACKUP_FILE));
        let raw = std::fs::read_to_string(&path).unwrap();
        assert_eq!(parse_settings_backup(&raw), Some((7, 42)));

        let mut other = Engine::new();
        other.session_path = dir.join("session.db");
        other.local_dir = files;
        std::fs::write(&path, "bozuk yedek").unwrap();
        assert!(other.restore_settings().is_err(), "bozuk yedek reddedilmeli");
        assert_eq!((other.cache_limit_gb, other.sync_interval_min), (10, 15),
            "başarısız geri yükleme mevcut ayarları bozmamalı");

        std::fs::write(&path, &raw).unwrap();
        assert_eq!(other.restore_settings().unwrap(), (7, 42));
        let saved = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        assert!(saved.contains("7") && saved.contains("42"), "settings.json güncellenmeli: {}", saved);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_write_is_atomic_and_overwrites_cleanly() {
        let dir = test_dir("settings_atomic");
        let path = dir.join("settings.json");
        let first = serde_json::json!({"cache_limit_gb": 10, "sync_interval_min": 15});
        let second = serde_json::json!({"cache_limit_gb": 25, "sync_interval_min": 30});
        assert!(write_json_atomic(&path, &first).is_ok());
        assert!(write_json_atomic(&path, &second).is_ok());
        let raw = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["cache_limit_gb"], 25);
        assert_eq!(v["sync_interval_min"], 30);
        assert!(!dir.join("settings.json.tmp").exists(), "geçici dosya kalmamalı");
        // Bozuk kalan geçici dosya bir sonraki yazımda temizlenmeli.
        std::fs::write(dir.join("settings.json.tmp"), "bozuk").unwrap();
        assert!(write_json_atomic(&path, &first).is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first.to_string());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_backup_is_strict_and_clamped() {
        assert_eq!(parse_settings_backup(
            r#"{"app":"TeleDrive","version":1,"cache_limit_gb":10,"sync_interval_min":15}"#),
            Some((10, 15)));
        assert_eq!(parse_settings_backup(
            r#"{"app":"BaskaUyg","version":1,"cache_limit_gb":10,"sync_interval_min":15}"#), None);
        assert_eq!(parse_settings_backup(
            r#"{"app":"TeleDrive","version":2,"cache_limit_gb":10,"sync_interval_min":15}"#), None);
        assert_eq!(parse_settings_backup(
            r#"{"app":"TeleDrive","version":1}"#), None);
        assert_eq!(parse_settings_backup("bozuk metin"), None);
        assert_eq!(parse_settings_backup(
            r#"{"app":"TeleDrive","version":1,"cache_limit_gb":0,"sync_interval_min":99999}"#),
            Some((1, 1440)));
        assert_eq!(parse_settings_backup(
            r#"{"app":"TeleDrive","version":1,"cache_limit_gb":-1,"sync_interval_min":15}"#), None);
    }

    #[test]
    fn flood_wait_is_parsed_from_telegram_error() {
        assert_eq!(flood_seconds("request error: rpc error 420: FLOOD_WAIT_42"), Some(42));
        assert_eq!(flood_seconds("FLOOD_PREMIUM_WAIT_180"), Some(180));
        assert_eq!(flood_seconds("FLOOD_WAIT_"), None);
        assert_eq!(flood_seconds("rpc error 400: AUTH_TOKEN_EXPIRED"), None);
    }
}
