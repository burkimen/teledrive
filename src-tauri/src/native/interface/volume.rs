//! Birim bilgisi. Kapasite Telegram'ı temsil eder, yerel diski değil.

use winfsp_sys::{FSP_FILE_SYSTEM, FSP_FSCTL_VOLUME_INFO, NTSTATUS};

use crate::native::wide::{copy_into, STATUS_SUCCESS};

/// 1 PiB — Telegram pratikte sınırsız; sabit bir üst sınır göstermek
/// uygulamaların "disk dolu" demesini engeller.
const CAPACITY: u64 = 1024 * 1024 * 1024 * 1024 * 1024;

pub unsafe extern "C" fn get_volume_info(
    _file_system: *mut FSP_FILE_SYSTEM,
    volume_info: *mut FSP_FSCTL_VOLUME_INFO,
) -> NTSTATUS {
    eprintln!("[td] get_volume_info");
    if volume_info.is_null() {
        return STATUS_SUCCESS;
    }
    let info = &mut *volume_info;
    info.TotalSize = CAPACITY;
    info.FreeSize = CAPACITY;
    let label = "TeleDrive";
    info.VolumeLabelLength = (label.encode_utf16().count() * 2) as u16;
    copy_into(&mut info.VolumeLabel, label);
    STATUS_SUCCESS
}
