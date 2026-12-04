//! Windows-side helpers shared by the gateway process: drive letter
//! validation, WinFsp detection, autostart registry and path probing.
//! Nothing here touches the engine.

use std::path::{Path, PathBuf};

/// Console-less child process.
pub fn new_cmd(name: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(name);
    command.creation_flags(0x08000000);
    command
}

pub fn autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .and_then(|key| key.get_value::<String, _>("TeleDrive"))
        .is_ok()
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE)
        .map_err(|error| error.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        // `--tray`: oturum açılışında pencere açılmasın, yalnız tepsiye gelsin.
        key.set_value("TeleDrive", &format!("\"{}\" --tray", exe.display()))
            .map_err(|error| error.to_string())?;
        if autostart_enabled() { Ok(()) }
        else { Err("Registry kaydı yazıldı ama okunarak doğrulanamadı.".into()) }
    } else {
        let _ = key.delete_value("TeleDrive");
        if autostart_enabled() { Err("Registry kaydı silindi ama hâlâ okunuyor.".into()) }
        else { Ok(()) }
    }
}

/// A drive letter arrives from the WebView, so it is reduced to one ASCII
/// letter before it can reach a PowerShell command line.
pub fn normalize_drive_letter(raw: &str) -> Result<String, String> {
    let letter = raw.trim().trim_end_matches(':').to_uppercase();
    if letter.len() == 1 && letter.as_bytes()[0].is_ascii_uppercase() {
        Ok(letter)
    } else {
        Err(format!("Geçersiz sürücü harfi: {:?}", raw))
    }
}

/// `Test-Path` output is parsed from real text; an unclear answer is an error,
/// never a silent "drive missing".
pub fn parse_test_path(success: bool, stdout: &str, stderr: &str) -> Result<bool, String> {
    let text = stdout.trim();
    if !success {
        return Err(format!("Test-Path başarısız: {}", stderr.trim()));
    }
    if text.eq_ignore_ascii_case("True") { Ok(true) }
    else if text.eq_ignore_ascii_case("False") { Ok(false) }
    else { Err(format!("Test-Path beklenmeyen yanıt: {:?}", text)) }
}

pub fn test_path_probe(letter: &str) -> Result<bool, String> {
    let probe = format!("Test-Path '{}:\\'", letter);
    let out = new_cmd("powershell.exe")
        .args(["-NoProfile", "-Command", &probe])
        .output()
        .map_err(|error| format!("PowerShell başlatılamadı: {}", error))?;
    parse_test_path(out.status.success(),
                    &String::from_utf8_lossy(&out.stdout),
                    &String::from_utf8_lossy(&out.stderr))
}

pub fn test_path_is_true(letter: &str) -> bool {
    test_path_probe(letter).unwrap_or(false)
}

pub fn mounted_letters() -> Vec<String> {
    ["T", "Z", "Y", "X", "W"].iter()
        .filter(|letter| test_path_is_true(letter))
        .map(|letter| format!("{}:", letter))
        .collect()
}

/// WinFsp writes its keys under WOW6432Node on 64-bit Windows.
pub fn winfsp_status() -> serde_json::Value {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(r"SOFTWARE\WOW6432Node\WinFsp")
        .or_else(|_| hklm.open_subkey(r"SOFTWARE\WinFsp")).ok();
    let dir: Option<String> = key.as_ref()
        .and_then(|entry| entry.get_value::<String, _>("InstallDir").ok());

    let dll = dir.as_ref()
        .map(|base| Path::new(base).join(r"bin\winfsp-x64.dll").exists()).unwrap_or(false);
    let launcher = dir.as_ref()
        .map(|base| Path::new(base).join(r"bin\launcher-x64.exe").exists()).unwrap_or(false);
    let service = new_cmd("sc.exe").args(["query", "WinFsp.Launcher"])
        .output().ok().map(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).to_uppercase().contains("RUNNING")
        }).unwrap_or(false);
    let installed = key.is_some() && dll && launcher;

    serde_json::json!({
        "installed": installed,
        "service_running": service,
        "ready": installed && service,
        "details": {
            "registry": key.is_some(),
            "driver_dll": dll,
            "launcher": launcher,
            "service": service,
            "install_dir": dir.unwrap_or_default(),
        }
    })
}

pub fn winfsp_install() -> Result<(), String> {
    let script = r#"$m = Join-Path $env:TEMP 'winfsp-2.2.26323.msi'
Invoke-WebRequest -Uri 'https://github.com/winfsp/winfsp/releases/download/v2.2/winfsp-2.2.26323.msi' -OutFile $m
$p = Start-Process -FilePath msiexec.exe -ArgumentList ('/i "' + $m + '" /qn /norestart') -Verb RunAs -Wait -PassThru
Write-Output "MSI_EXIT=$($p.ExitCode)"
if ($p.ExitCode -ne 0) { exit $p.ExitCode }"#;
    let out = new_cmd("powershell.exe")
        .args(["-NoProfile", "-Command", script])
        .output().map_err(|error| error.to_string())?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let code = out.status.code().unwrap_or(-1);
        if code == 1619 {
            return Err("UAC onayı verilmedi (ERROR_INSTALL_CANCEL 1619); WinFsp kurulmadı.".into());
        }
        return Err(format!("WinFsp kurulumu başarısız (MSI kodu {}): {}", code, detail));
    }
    if winfsp_status().get("installed").and_then(|value| value.as_bool()).unwrap_or(false) {
        Ok(())
    } else {
        Err("Kurulum bitirdi ama WinFsp registry/DLL doğrulaması başarısız. UAC onayı verilmemiş olabilir.".into())
    }
}

pub fn drive_status() -> serde_json::Value {
    serde_json::json!({ "mounted": mounted_letters() })
}

pub fn open_folder_at(dir: &Path) -> Result<(), String> {
    opener::open(dir).map_err(|error| error.to_string())
}

/// Cheap fingerprint of the local folder: file count, total bytes, newest mtime.
pub fn fingerprint_payload(dir: &Path) -> serde_json::Value {
    let mut count: u64 = 0;
    let mut bytes: u64 = 0;
    let mut newest: u64 = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            if path.is_file() {
                if let Ok(metadata) = entry.metadata() {
                    count += 1;
                    bytes += metadata.len();
                    if let Ok(modified) = metadata.modified() {
                        let secs = modified.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                        if secs > newest { newest = secs; }
                    }
                }
            }
        }
    }
    serde_json::json!({ "count": count, "bytes": bytes, "newest": newest, "dir": dir.to_string_lossy() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_letter_is_single_ascii_letter() {
        assert_eq!(normalize_drive_letter("t").unwrap(), "T");
        assert_eq!(normalize_drive_letter(" Z: ").unwrap(), "Z");
        assert!(normalize_drive_letter("").is_err());
        assert!(normalize_drive_letter("TT").is_err());
        assert!(normalize_drive_letter("T: || calc.exe").is_err());
    }

    #[test]
    fn test_path_output_is_parsed_without_false_negative() {
        assert_eq!(parse_test_path(true, "True\r\n", ""), Ok(true));
        assert_eq!(parse_test_path(true, "False\r\n", ""), Ok(false));
        assert!(parse_test_path(true, "TrueX\r\n", "").is_err());
        assert!(parse_test_path(false, "", "Access denied").is_err());
        assert!(parse_test_path(true, "", "").is_err());
    }
}
