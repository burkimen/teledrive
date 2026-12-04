//! `FSP_FILE_SYSTEM_INTERFACE` tablosu. Boş bırakılan her callback için WinFsp
//! `STATUS_INVALID_DEVICE_REQUEST` döndürür; hangisini yazdıysak yalnız o çalışır.

mod dirs;
mod file;
mod volume;
mod write;

pub use volume::get_volume_info;

use winfsp_sys::FSP_FILE_SYSTEM_INTERFACE;

pub fn build() -> Box<FSP_FILE_SYSTEM_INTERFACE> {
    // `Option<extern "C" fn>` alanları `None` (null) olarak sıfırlanır.
    let mut table: Box<FSP_FILE_SYSTEM_INTERFACE> = Box::new(unsafe { std::mem::zeroed() });
    table.GetVolumeInfo = Some(volume::get_volume_info);
    table.GetSecurityByName = Some(file::get_security_by_name);
    table.Open = Some(file::open);
    table.GetFileInfo = Some(file::get_file_info);
    table.Create = Some(write::create);
    table.Overwrite = Some(write::overwrite);
    table.Write = Some(write::write);
    table.Flush = Some(write::flush);
    table.SetFileSize = Some(write::set_file_size);
    table.SetBasicInfo = Some(write::set_basic_info);
    table.SetDelete = Some(write::set_delete);
    table.CanDelete = Some(write::can_delete);
    table.Rename = Some(write::rename);
    table.Cleanup = Some(write::cleanup);
    table.Read = Some(file::read);
    table.Close = Some(file::close);
    table.ReadDirectory = Some(dirs::read_directory);
    table.GetDirInfoByName = Some(dirs::get_dir_info_by_name);
    table
}
