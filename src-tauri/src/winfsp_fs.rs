
// konsol penceresi açmadan alt süreç çalıştır
fn new_cmd(name: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(name);
    c.creation_flags(0x08000000);
    c
}

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use winfsp::filesystem::{DirBuffer, DirInfo, DirMarker, FileInfo, FileSecurity, FileSystemContext, OpenFileInfo, VolumeInfo, WideNameInfo};
use winfsp::host::{FileSystemHost, FileSystemParams, VolumeParams};
use winfsp::U16CStr;
use winfsp_sys::{FILE_ACCESS_RIGHTS, FILE_FLAGS_AND_ATTRIBUTES};

/// Son çağrılan dizin okumalarında Windows'un verdiği marker'lar.
/// read_directory'nin neden ilerlemediğini görmek için tutulur.
pub static RDIR_LEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static MARKER_TRACE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub static OPEN_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RDIR_STATS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RDIR_BYTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub struct PassthroughFs {
    pub root: PathBuf,
    pub dir_buf: DirBuffer,
    /// Telegram'daki dosyalar. Yerelde kopyası olmasa da sürücüde görünür;
    /// açıldığında indirilir. "Sınırsız" olan kısım burasıdır.
    pub remote: std::sync::Arc<std::sync::Mutex<Vec<crate::virtual_tree::TreeFile>>>,
    /// Talep üzerine indirme için gateway adresi.
    pub gateway: std::sync::Arc<std::sync::Mutex<Option<(u16, String)>>>,
    /// `set_delete(true)` ile işaretlenen yollar; gerçek silme `cleanup`'ta olur.
    pub pending_delete: std::sync::Mutex<std::collections::HashSet<PathBuf>>,
}

static HOST: std::sync::Mutex<Option<&'static mut FileSystemHost<PassthroughFs>>> = std::sync::Mutex::new(None);

fn debug_note(line: &str) {
    if std::env::var("TELEDRIVE_DEBUG").is_err() { return; }
    let dir = std::env::var("APPDATA").map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from(".")).join("TeleDrive");
    let _ = std::fs::create_dir_all(&dir);
    use std::io::Write as _;
    if let Ok(mut handle) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("mount-debug.log")) {
        let _ = writeln!(handle, "{}", line);
    }
}

fn to_string(name: &U16CStr) -> String {
    String::from_utf16_lossy(name.as_slice())
}
// Sanal sürücüden gelen ad kök dizinin dışına çıkamaz. '..', mutlak yol veya
// sürücü öneki reddedilir; aksi halde T:\ üzerinden C:\Windows yazılabilir.
fn safe_local_path(root: &Path, name: &str) -> Option<PathBuf> {
    let trimmed = name.trim_start_matches(['\\', '/']);
    if trimmed.is_empty() { return Some(root.to_path_buf()); }
    let rel = Path::new(trimmed);
    for comp in rel.components() {
        match comp {
            std::path::Component::Normal(_) | std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => return None,
        }
    }
    let joined = root.join(rel);
    if joined.starts_with(root) { Some(joined) } else { None }
}

fn fill_info(path: &Path, fi: &mut FileInfo) {
    if let Ok(md) = fs::metadata(path) {
        fi.file_attributes = if md.is_dir() { 0x10 } else { 0x80 };
        fi.file_size = md.len();
        fi.allocation_size = (md.len() + 4095) / 4096 * 4096;
    } else {
        fi.file_attributes = 0x80;
    }
}

impl PassthroughFs {
    /// Dizin için görünen adlar: yerel dosyalar + Telegram'da olup yerelde
    /// olmayanlar + alt klasörler. Sıra kararlı olmalı, yoksa Windows'un
    /// devam işareti yanlış yere düşer.
    fn visible_names(&self, context: &Path) -> Vec<String> {
        let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        if let Ok(entries) = fs::read_dir(context) {
            for entry in entries.flatten() {
                names.insert(entry.file_name().to_string_lossy().to_string());
            }
        }
        // Telegram'daki dosya ve klasörler de görünür; açılınca indirilir.
        let prefix = context
            .strip_prefix(&self.root)
            .ok()
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if let Ok(remote) = self.remote.lock() {
            for file in remote.iter() {
                let rest = if prefix.is_empty() {
                    file.path.as_str()
                } else {
                    match file.path.strip_prefix(&format!("{}/", prefix)) {
                        Some(rest) => rest,
                        None => continue,
                    }
                };
                if rest.is_empty() || rest.contains('/') && rest.split('/').next().unwrap_or("").is_empty() {
                    continue;
                }
                if let Some(head) = rest.split('/').next() {
                    if !head.is_empty() {
                        names.insert(head.to_string());
                    }
                }
            }
        }
        names.into_iter().collect()
    }

    /// Yerelde yoksa Telegram'dan indirir. Sürücü `read` çağrısı senkrondur,
    /// bu yüzden gateway'e bloklayan bir HTTP isteği gönderilir.
    fn ensure_local(&self, path: &Path) -> Result<(), windows::Win32::Foundation::NTSTATUS> {
        if path.exists() { return Ok(()); }
        let name = path
            .strip_prefix(&self.root)
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .map_err(|_| windows::Win32::Foundation::STATUS_OBJECT_NAME_NOT_FOUND)?;
        let id = {
            let remote = self.remote.lock().map_err(|_| windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
            remote.iter().find(|file| file.path == name).map(|file| file.id)
        };
        let Some(id) = id else {
            return Err(windows::Win32::Foundation::STATUS_OBJECT_NAME_NOT_FOUND);
        };
        let endpoint = {
            let gateway = self.gateway.lock().map_err(|_| windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
            gateway.clone()
        };
        let Some((port, token)) = endpoint else { return Err(windows::Win32::Foundation::STATUS_ACCESS_DENIED) };
        let body = serde_json::json!({ "id": id, "name": name });
        let answer = ureq::post(&format!("http://127.0.0.1:{}/download", port))
            .set("x-teledrive-token", &token)
            .timeout(std::time::Duration::from_secs(180))
            .send_json(body);
        match answer {
            Ok(ref response) => {
                if path.exists() { Ok(()) } else { Err(windows::Win32::Foundation::STATUS_IO_DEVICE_ERROR) }
            }
            Err(error) => {
                Err(windows::Win32::Foundation::STATUS_IO_DEVICE_ERROR)
            }
        }
    }

    /// Yerelde yoksa sanal ağaçtan boyut/öznitelik verir.
    fn fill_info_smart(&self, path: &Path, info: &mut FileInfo) {
        if path.exists() {
            fill_info(path, info);
            return;
        }
        let name = path
            .strip_prefix(&self.root)
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if let Ok(remote) = self.remote.lock() {
            if let Some(file) = remote.iter().find(|file| file.path == name) {
                info.file_attributes = 0x80;
                info.file_size = file.size;
                info.allocation_size = (file.size + 4095) / 4096 * 4096;
                return;
            }
            // Altında dosya olan bir yol klasördür.
            let prefix = format!("{}/", name);
            if !name.is_empty() && remote.iter().any(|file| file.path.starts_with(&prefix)) {
                info.file_attributes = 0x10;
                info.file_size = 0;
                return;
            }
        }
        info.file_attributes = 0x80;
    }
}

impl FileSystemContext for PassthroughFs {
    type FileContext = PathBuf;

    fn get_security_by_name(
        &self,
        file_name: &U16CStr,
        _sd: Option<&mut [std::ffi::c_void]>,
        _resolver: impl FnOnce(&U16CStr) -> Option<FileSecurity>,
    ) -> winfsp::Result<FileSecurity> {
        let p = safe_local_path(&self.root, &to_string(file_name))
            .ok_or(windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        if p.exists() {
            let mut fi = FileInfo::default();
            fill_info(&p, &mut fi);
            Ok(FileSecurity { reparse: false, sz_security_descriptor: 0, attributes: fi.file_attributes })
        } else {
            Err(windows::Win32::Foundation::STATUS_OBJECT_NAME_NOT_FOUND.into())
        }
    }

    fn open(
        &self,
        file_name: &U16CStr,
        _create_options: u32,
        _granted_access: FILE_ACCESS_RIGHTS,
        file_info: &mut OpenFileInfo,
    ) -> winfsp::Result<Self::FileContext> {
        let p = safe_local_path(&self.root, &to_string(file_name))
            .ok_or(windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        // Windows bir dosyayı kaydederken `open` çağrısı gelebilir; dosya
        // yoksa hata dönmek yazmayı tamamen engeller (kullanıcı kaydedemez).
        // Üst dizin yoksa oluşturulmaz: yol gerçekten geçersizse hata doğrudur.
        if !p.exists() {
            // Dosya Telegram'da duruyor olabilir: açılmadan önce indirilir.
            // Bu yapılmazsa okuma "bulunamadı" ya da boş dosyayla biter.
            let _ = self.ensure_local(&p);
        }
        if !p.exists() {
            debug_note(&format!("open yok -> oluştur: {:?} opts={:#x}", p, _create_options));
            let creatable = _create_options & 0x0000_0001 == 0; // not FILE_DIRECTORY_FILE
            if creatable && p.parent().map(|parent| parent.exists()).unwrap_or(false) {
                File::create(&p).map_err(|error| {
                    debug_note(&format!("open-create HATA {:?}: {}", p, error));
                    windows::Win32::Foundation::STATUS_ACCESS_DENIED
                })?;
            } else {
                return Err(windows::Win32::Foundation::STATUS_OBJECT_NAME_NOT_FOUND.into());
            }
        }
        // KRİTİK: dosya/dizin bilgisi burada doldurulmalı. file_attributes=0
        // kalırsa Windows yolu ne dosya ne dizin sayar ve QueryDirectory
        // hiç çağrılmaz — sonuç: erişimde "Parametre hatalı" (87).
        self.fill_info_smart(&p, file_info.as_mut());
        Ok(p)
    }

    fn close(&self, _context: Self::FileContext) {}

    // Windows T:\ açarken hacim bilgisi ister. Varsayılan implementasyon
    // STATUS_INVALID_DEVICE_REQUEST döndürdüğü için sürücü "Parametre hatalı"
    // veriyordu.
    fn get_volume_info(&self, out_volume_info: &mut VolumeInfo) -> winfsp::Result<()> {
        // Telegram pratikte sınırsız: 1 PB gösterilir (videoda da böyle).
        const PB: u64 = 1024 * 1024 * 1024 * 1024 * 1024;
        out_volume_info.total_size = PB;
        out_volume_info.free_size = PB.saturating_sub(0);
        out_volume_info.set_volume_label("TeleDrive");
        Ok(())
    }

    fn get_file_info(&self, context: &Self::FileContext, file_info: &mut FileInfo) -> winfsp::Result<()> {
        self.fill_info_smart(context, file_info);
        Ok(())
    }

    fn read(&self, context: &Self::FileContext, buffer: &mut [u8], offset: u64) -> winfsp::Result<u32> {
        // Dosya yerelde yoksa Telegram'dan indirilir; sürücü bunu şeffaf yapar.
        self.ensure_local(context)?;
        let mut f = File::open(context).map_err(|_| windows::Win32::Foundation::STATUS_OBJECT_NAME_NOT_FOUND)?;
        f.seek(SeekFrom::Start(offset)).map_err(|_| windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST)?;
        let n = f.read(buffer).map_err(|_| windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST)?;
        Ok(n as u32)
    }

    /// Windows `FlushFileBuffers` çağırır; uygulanmazsa `fsync` çağıran her
    /// program "Bad file descriptor" alır (ofis, video kaydı, veritabanı).
    fn flush(&self, context: Option<&Self::FileContext>, file_info: &mut FileInfo) -> winfsp::Result<()> {
        if let Some(path) = context {
            if let Ok(handle) = OpenOptions::new().write(true).open(path) {
                let _ = handle.sync_all();
            }
            fill_info(path, file_info);
        }
        Ok(())
    }

    /// Dosya boyutunu ayarlar. Windows her yazmada bunu çağırır; eksikse
    /// işlem "Yanlış işlev" (ERROR_INVALID_FUNCTION) ile düşer.
    fn set_file_size(
        &self,
        context: &Self::FileContext,
        new_size: u64,
        _set_allocation_size: bool,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<()> {
        let handle = OpenOptions::new().write(true).open(context)
            .map_err(|error| {
                debug_note(&format!("set_file_size HATA {:?}: {}", context, error));
                windows::Win32::Foundation::STATUS_ACCESS_DENIED
            })?;
        handle.set_len(new_size).map_err(|error| {
            debug_note(&format!("set_len HATA {:?}: {}", context, error));
            windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST
        })?;
        drop(handle);
        fill_info(context, file_info);
        Ok(())
    }

    /// Silme bayrağı. Windows önce işaretler, sonra `cleanup` gelir; işaret
    /// saklanmazsa DeleteFile sessizce hiçbir şey yapmaz.
    fn set_delete(&self, context: &Self::FileContext, _file_name: &U16CStr, delete: bool) -> winfsp::Result<()> {
        if let Ok(mut marked) = self.pending_delete.lock() {
            if delete { marked.insert(context.clone()); } else { marked.remove(context); }
        }
        Ok(())
    }

    /// Yeniden adlandırma ve taşıma. Hedef varsa ve üzerine yazma istenmediyse
    /// çakışma bildirilir; sessizce ezmek veri kaybıdır.
    fn rename(
        &self,
        context: &Self::FileContext,
        _file_name: &U16CStr,
        new_file_name: &U16CStr,
        replace_if_exists: bool,
    ) -> winfsp::Result<()> {
        let target = safe_local_path(&self.root, &to_string(new_file_name))
            .ok_or(windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        if let Some(parent) = target.parent() { let _ = fs::create_dir_all(parent); }
        if target.exists() && !replace_if_exists {
            return Err(windows::Win32::Foundation::STATUS_OBJECT_NAME_COLLISION.into());
        }
        fs::rename(context, &target).map_err(|error| {
            debug_note(&format!("rename HATA {:?} -> {:?}: {}", context, target, error));
            winfsp::FspError::from(windows::Win32::Foundation::STATUS_ACCESS_DENIED)
        })
    }

    /// Windows yazma sonrası temel bilgileri günceller. Varsayılan uygulama
    /// STATUS_INVALID_DEVICE_REQUEST döndürdüğü için yazma "Yanlış işlev" ile
    /// düşüyordu; burada bilgi tazelenip başarı bildirilir.
    #[allow(clippy::too_many_arguments)]
    fn set_basic_info(
        &self,
        context: &Self::FileContext,
        _file_attributes: u32,
        _creation_time: u64,
        _last_access_time: u64,
        last_write_time: u64,
        _last_change_time: u64,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<()> {
        if last_write_time != 0 {
            debug_note(&format!("set_basic_info {:?} write_time={}", context, last_write_time));
        }
        fill_info(context, file_info);
        Ok(())
    }

    /// Var olan dosyayı keser. Bu olmadan `File::create` mevcut dosyada
    /// başarısız oluyor ve sürücüye yazma tamamen engelleniyor.
    fn overwrite(
        &self,
        context: &Self::FileContext,
        _file_attributes: FILE_FLAGS_AND_ATTRIBUTES,
        _replace_file_attributes: bool,
        allocation_size: u64,
        _extra_buffer: Option<&[u8]>,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<()> {
        debug_note(&format!("overwrite {:?} size={}", context, allocation_size));
        let handle = OpenOptions::new().write(true).truncate(true).open(context)
            .map_err(|error| {
                debug_note(&format!("overwrite HATA {:?}: {}", context, error));
                windows::Win32::Foundation::STATUS_ACCESS_DENIED
            })?;
        if allocation_size > 0 { let _ = handle.set_len(allocation_size); }
        drop(handle);
        fill_info(context, file_info);
        Ok(())
    }

    fn write(
        &self,
        context: &Self::FileContext,
        buffer: &[u8],
        offset: u64,
        _write_to_eof: bool,
        _constrained_io: bool,
        file_info: &mut FileInfo,
    ) -> winfsp::Result<u32> {
        let mut f = OpenOptions::new().write(true).open(context)
            .map_err(|_| windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        f.seek(SeekFrom::Start(offset)).map_err(|_| windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST)?;
        f.write_all(buffer).map_err(|_| windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST)?;
        f.flush().map_err(|_| windows::Win32::Foundation::STATUS_INVALID_DEVICE_REQUEST)?;
        fill_info(context, file_info);
        Ok(buffer.len() as u32)
    }

    /// Windows tek bir girişi adıyla sorduğunda kullanılır; toplu listeden
    /// bağımsız çalıştığı için listeleme sorununa karşı ikinci bir yol.
    fn get_dir_info_by_name(
        &self,
        context: &Self::FileContext,
        file_name: &U16CStr,
        out_dir_info: &mut DirInfo,
    ) -> winfsp::Result<()> {
        let name = to_string(file_name);
        let target = safe_local_path(&self.root, &name)
            .ok_or(windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        let _ = context;
        self.fill_info_smart(&target, out_dir_info.file_info_mut());
        out_dir_info.set_name(name.as_str())?;
        Ok(())
    }

    fn read_directory(
        &self,
        context: &Self::FileContext,
        _pattern: Option<&U16CStr>,
        mut marker: DirMarker,
        buffer: &mut [u8],
    ) -> winfsp::Result<u32> {
        // Windows bu callback'e değişken boyutlu tampon veriyor (ilk çağrı 664
        // bayt = 4 giriş, sonra 4384) ve her çağrıda "buradan devam et" işareti
        // yolluyor. WinFsp'nin kendi marker eşleştirmesi ilerlemiyordu, bu
        // yüzden konumu listede kendimiz bulup yalnız kalan pencereyi yazıyoruz
        // ve işareti sıfırlayıp tamponu baştan okutuyoruz.
        // Sıra KARARLI olmalı: `fs::read_dir` her çağrıda farklı sırada
        // dönebildiği için marker yanlış konuma düşüyor ve aradaki dosyalar
        // listeden atlanıyordu (89 dosyadan 34'ü görünmüyordu).
        let mut names: Vec<String> = vec![".".to_string(), "..".to_string()];
        names.extend(self.visible_names(context));
        let from = match marker.inner_as_cstr() {
            Some(raw) => {
                let target = to_string(raw);
                names.iter().position(|name| name == &target).map(|index| index + 1).unwrap_or(0)
            }
            None => 0,
        };
        RDIR_STATS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        let lock = self.dir_buf.acquire(true, None)?;
        for name in &names[from..] {
            let mut info = DirInfo::<255>::new();
            if name == "." || name == ".." {
                info.file_info_mut().file_attributes = 0x10;
                info.file_info_mut().file_size = 0;
            } else {
                self.fill_info_smart(&context.join(name), info.file_info_mut());
            }
            info.set_name(name.as_str())?;
            lock.write(&mut info)?;
        }
        // Tampon, kilit bırakıldıktan sonra okunmalı: kilit eldeyken WinFsp
        // aynı tamponu okumaya izin vermiyor ve çağrı kilitleniyor (ölçüldü).
        drop(lock);
        marker.reset();
        let written = self.dir_buf.read(marker, buffer);
        Ok(written)
    }

    fn create(
        &self,
        file_name: &U16CStr,
        create_options: u32,
        _granted_access: FILE_ACCESS_RIGHTS,
        _file_attributes: FILE_FLAGS_AND_ATTRIBUTES,
        _security_descriptor: Option<&[std::ffi::c_void]>,
        _allocation_size: u64,
        _extra_buffer: Option<&[u8]>,
        _extra_is_reparse: bool,
        file_info: &mut OpenFileInfo,
    ) -> winfsp::Result<Self::FileContext> {
        let p = safe_local_path(&self.root, &to_string(file_name))
            .ok_or(windows::Win32::Foundation::STATUS_ACCESS_DENIED)?;
        // NtCreateFile: FILE_DIRECTORY_FILE (0x1) = klasör oluşturma isteği.
        // Paylaşılan dosya sisteminde klasör, dosya olarak yanlış dosya olarak oluşturulmasın.
        const FILE_DIRECTORY_FILE: u32 = 0x00000001;
        debug_note(&format!("create file={:?} path={:?} opts={:#x} is_dir={}", to_string(file_name), p, create_options, p.is_dir()));
        if p.is_dir() || (create_options & FILE_DIRECTORY_FILE) != 0 {
            fs::create_dir_all(&p).map_err(|error| {
                debug_note(&format!("create_dir_all HATA {:?}: {}", p, error));
                windows::Win32::Foundation::STATUS_ACCESS_DENIED
            })?;
        }
        else {
            if let Some(parent) = p.parent() { fs::create_dir_all(parent).ok(); }
            File::create(&p).map_err(|error| {
                debug_note(&format!("File::create HATA {:?}: {}", p, error));
                windows::Win32::Foundation::STATUS_ACCESS_DENIED
            })?;
            debug_note(&format!("File::create OK {:?}", p));
        }
        let _ = file_info;
        Ok(p)
    }

    fn cleanup(&self, context: &Self::FileContext, file_name: Option<&U16CStr>, flags: u32) {
        // WinFsp: FSP_CLEANUP_FLAG_DELETE_ON_CLOSE (0x00000004)
        let marked = self.pending_delete.lock().map(|mut set| set.remove(context)).unwrap_or(false);
        if flags & 0x4 != 0 || marked {
            let removed = if context.is_dir() { fs::remove_dir(context) } else { fs::remove_file(context) };
            if let Err(error) = removed {
                debug_note(&format!("cleanup silme HATA {:?}: {}", context, error));
            }
        }
        let _ = file_name;
    }
}

fn ensure_dll_path() {
    // Delay-loaded winfsp-x64.dll, registry'deki InstallDir altında; PATH'e ekle.
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(r"SOFTWARE\WOW6432Node\WinFsp")
        .or_else(|_| hklm.open_subkey(r"SOFTWARE\WinFsp"));
    if let Ok(key) = key {
        if let Ok(dir) = key.get_value::<String, _>("InstallDir") {
            let bin = Path::new(&dir).join("bin");
            let current = std::env::var("PATH").unwrap_or_default();
            if !current.to_lowercase().contains(&bin.to_string_lossy().to_lowercase()) {
                std::env::set_var("PATH", format!("{};{}", bin.display(), current));
            }
        }
    }
}

pub fn mount(
    root: PathBuf,
    drive: &str,
    remote: std::sync::Arc<std::sync::Mutex<Vec<crate::virtual_tree::TreeFile>>>,
    gateway: std::sync::Arc<std::sync::Mutex<Option<(u16, String)>>>,
) -> Result<(), String> {
    ensure_dll_path();
    winfsp::winfsp_init().map_err(|e| format!("WinFsp başlatılamadı: {}", e))?;
    let fs = PassthroughFs {
        root,
        dir_buf: DirBuffer::new(),
        pending_delete: std::sync::Mutex::new(std::collections::HashSet::new()),
        remote,
        gateway,
    };
    // Boş FileSystemName / 0 sektör boyutu bazı Windows sürümlerinde
    // mount sonrası "Parametre hatalı" (ERROR_INVALID_PARAMETER) üretir.
    let mut params = VolumeParams::new();
    params.filesystem_name("TeleDrive");
    // SectorSize ile SectorsPerAllocationUnit BİRLİKTE ayarlanmalı; biri 0
    // kalırsa Windows erişimde ERROR_INVALID_PARAMETER (87) döndürür.
    params.sector_size(512);
    params.sectors_per_allocation_unit(1);
    params.max_component_length(255);
    // Windows artık her dizin girişini adıyla ayrı soruyor; toplu liste tamponu
    // hiç kullanılmıyor. Toplu listeleme WinFsp katmanında marker'ı
    // ilerletemiyordu; bu yol o sorunu tamamen atlıyor.
    let mut options = FileSystemParams::default_params(params);
    options.use_dir_info_by_name = true;
    let mut host = FileSystemHost::new_with_options(options, fs)
        .map_err(|e| format!("FS host hatası: {}", e))?;
    let letter = drive.trim_end_matches(':');
    host.mount(format!("{}:", letter)).map_err(|e| {
        if e.to_string().contains("0xD0000035") {
            format!("{}: sürücüsü zaten bağlı; önce Kaldır ile kapatın.", letter.to_uppercase())
        } else { format!("Mount hatası: {}", e) }
    })?;
    host.start().map_err(|e| format!("Dispatcher hatası: {}", e))?;
    let drive_root = PathBuf::from(format!("{}:\\", letter.to_uppercase()));
    // Mount çağrısının başarılı dönmesi tek başına kanıt değil. Sürücüyü
    // ayrı bir Windows işleminden Test-Path ile sorgula (aynı işlemde
    // GetFileAttributes "Yanlış işlev" dönebiliyor).
    let test_cmd = format!("Test-Path '{}'", drive_root.display());
    let mut visible = false;
    let mut last_probe = String::from("sorgu yapılamadı");
    for _ in 0..30 {
        if let Ok(out) = new_cmd("powershell.exe")
            .args(["-NoProfile", "-Command", &test_cmd]).output()
        {
            last_probe = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if last_probe.eq_ignore_ascii_case("True") { visible = true; break; }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if !visible {
        host.unmount();
        return Err(format!("{} sürücüsü mount sonrası doğrulanamadı (Test-Path: {}); bağlantı geri alındı.", drive_root.display(), last_probe));
    }

    // Görünürlük tek başına kanıt değil: sürücüye gerçekten yazılıp okunabiliyor
    // mu? Yazma/okuma başarısızsa "bağlandı" demek kullanıcıyı yanıltır.
    let probe_file = drive_root.join(format!("_teledrive_selftest_{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&probe_file);
    let payload = b"teledrive-selftest";
    let create_result = std::fs::File::create(&probe_file);
    let create_ok = create_result.is_ok();
    let write_ok = match create_result {
        Ok(mut handle) => {
            use std::io::Write as _;
            let written = handle.write_all(payload).is_ok() && handle.flush().is_ok();
            drop(handle);
            written
        }
        Err(_) => false,
    };
    let read_ok = std::fs::read(&probe_file).map(|bytes| bytes == payload).unwrap_or(false);
    let _ = std::fs::remove_file(&probe_file);
    if !(create_ok && write_ok && read_ok) {
        host.unmount();
        return Err(format!(
            "{} sürücüsü görünüyor ama yazma testi başarısız (oluşturma: {}, yazma: {}, okuma: {}); bağlantı geri alındı.",
            drive_root.display(), create_ok, write_ok, read_ok
        ));
    }
    let leaked: &'static mut FileSystemHost<PassthroughFs> = Box::leak(Box::new(host));
    // Mutex yerine static mut kullanmak, Tauri'nin birden fazla iş parçacığından
    // gelen mount/unmount çağrılarında tanımsız davranış üretiyordu.
    let mut guard = HOST.lock().map_err(|e| format!("Sürücü kilidi bozuldu: {}", e))?;
    if let Some(old) = guard.take() { old.unmount(); }
    *guard = Some(leaked);
    Ok(())
}

/// Sürücü gerçekten bağlı mı? Çıkış öncesi güvenli kaldırma için gerekir.
pub fn is_mounted() -> bool {
    HOST.lock().map(|g| g.is_some()).unwrap_or(false)
}

pub fn unmount() {
    if let Ok(mut guard) = HOST.lock() {
        if let Some(host) = guard.take() { host.unmount(); }
    }
}


mod tests {
    use super::*;

    #[test]
    fn virtual_drive_path_cannot_escape_root() {
        let root = Path::new(r"C:\TeleDriveVirtual");
        assert_eq!(safe_local_path(root, r"\dosya.txt"), Some(root.join("dosya.txt")));
        assert_eq!(safe_local_path(root, r"\alt\dosya.txt"), Some(root.join(r"alt\dosya.txt")));
        assert_eq!(safe_local_path(root, "\\"), Some(root.to_path_buf()));
        assert_eq!(safe_local_path(root, r"..\..\Windows\system.ini"), None);
        assert_eq!(safe_local_path(root, r"C:\Windows\system.ini"), None);
        assert_eq!(safe_local_path(root, r"alt\..\..\kotu.exe"), None);
    }
}
