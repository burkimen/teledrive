//! Tek örnek kilidi.
//!
//! Windows'ta adlandırılmış mutex süreçler arası görünür: ikinci kopya
//! açıldığında yeni pencere açmak yerine var olan pencere öne gelir.
//! Böylece iki arayüz aynı anda motora komut yağdırmaz.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

const MUTEX_NAME: &str = "Local\\TeleDrive.SingleInstance";

/// Zaten çalışan bir kopya var mı? Kilit tutulduysa `true`.
pub fn already_running() -> bool {
    let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        // Tutamaç süreç ömrü boyunca bırakılmaz: kilit açılmasın.
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if handle.is_err() {
            return false;
        }
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// Var olan pencereyi öne getirir; kullanıcı ikinci kez açtığında boş ekranla
/// karşılaşmasın, ilk pencere karşısına gelsin.
pub fn focus_existing() {
    let title: Vec<u16> = "TeleDrive".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let found = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr()));
        if let Ok(hwnd) = found {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}
