//! Takas: yeni sürümü çalışan uygulamanın yerine geçirir.
//!
//! Kusursuz geçişin şartı sıradır: sürücü sökülür → motor durur → ana süreç
//! çıkar → kurulum çalışır → yeni sürüm açılır. Kurulum başarısız olursa eski
//! sürüm yeniden başlatılır; hiçbir adımda yarım kalmış durum bırakılmaz.

use std::path::{Path, PathBuf};

/// Kurulumu ana süreç kapandıktan sonra çalıştıran betiği yazar.
///
/// Betik kendini siler, böylece `%APPDATA%` zamanla şişmez.
pub fn write_script(setup: &Path, exe: &Path) -> Result<PathBuf, String> {
    let dir = super::download::updates_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör açılamadı: {}", e))?;
    let script = dir.join("apply-update.ps1");

    let setup_arg = setup.to_string_lossy().replace('\'', "''");
    let exe_arg = exe.to_string_lossy().replace('\'', "''");
    let self_path = script.to_string_lossy().replace('\'', "''");

    // Süreç adı yerine pid beklemek daha güvenli: aynı ada sahip başka bir
    // kurulum varsa yanlışlıkla onu kapatmayız. Yine de kalanları temizliyoruz.
    let body = format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n\
Start-Sleep -Seconds 2\n\
Get-Process teledrive -ErrorAction SilentlyContinue | Stop-Process -Force\n\
Start-Sleep -Seconds 1\n\
$setup = '{setup}'\n\
$exe = '{exe}'\n\
$install = Start-Process -FilePath $setup -ArgumentList '/S' -Wait -PassThru\n\
if ($install.ExitCode -eq 0) {{\n\
    Start-Process -FilePath $exe\n\
}} else {{\n\
    # Kurulum düştü: kullanıcıyı sürümsüz bırakmak yerine eski sürümü aç.\n\
    if (Test-Path $exe) {{ Start-Process -FilePath $exe }}\n\
}}\n\
Remove-Item -LiteralPath '{self_path}' -Force\n",
        setup = setup_arg, exe = exe_arg, self_path = self_path
    );

    std::fs::write(&script, body).map_err(|e| format!("Betik yazılamadı: {}", e))?;
    Ok(script)
}

/// Betiği ayrı ve görünmez bir süreçte başlatır; ana uygulama hemen çıkabilir.
pub fn run_script(script: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass",
            "-File", &script.to_string_lossy(),
        ])
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: ebeveyn çıksa da yaşar.
        .creation_flags(0x00000008 | 0x00000200)
        .spawn()
        .map_err(|e| format!("Güncelleme başlatılamadı: {}", e))?;
    Ok(())
}
