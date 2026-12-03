//! Birim parametreleri. Sektör ve bileşen uzunluğu birlikte ayarlanmazsa
//! Windows erişimde `ERROR_INVALID_PARAMETER` döndürür.

use winfsp_sys::FSP_FSCTL_VOLUME_PARAMS;

use crate::native::wide;

pub fn build(file_system_name: &str) -> Box<FSP_FSCTL_VOLUME_PARAMS> {
    let mut params: Box<FSP_FSCTL_VOLUME_PARAMS> = Box::new(unsafe { std::mem::zeroed() });
    // WinFsp yapı sürümünü boyuttan doğrular; 0 geçersizdir.
    params.Version = std::mem::size_of::<FSP_FSCTL_VOLUME_PARAMS>() as u16;
    params.SectorSize = 512;
    params.SectorsPerAllocationUnit = 1;
    params.MaxComponentLength = 255;
    // Dosya bilgisi önbelleği: 1 sn. Daha uzunu dışarıdan yapılan
    // değişiklikleri geciktirir.
    params.FileInfoTimeout = 1000;
    params.VolumeSerialNumber = 0x5444_5256; // "TDRV"
    wide::copy_into(&mut params.FileSystemName, file_system_name);
    params.set_CaseSensitiveSearch(0);
    // WinFsp başlatma gereklilikleri; eksik olursa birim oluşmaz ya da
    // tampon yönetimi bozulur (bkz. winfsp/winfsp#55).
    params.set_AlwaysUseDoubleBuffering(1);
    params.set_HardLinks(0);
    params.set_UmFileContextIsFullContext(0);
    params.set_UmFileContextIsUserContext2(1);
    params
}
