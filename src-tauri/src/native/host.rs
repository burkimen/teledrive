//! Birimi bağlar, dispatcher'ı başlatır, kaldırır.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use winfsp_sys::*;

use crate::native::dll;
use crate::native::interface;
use crate::native::params;
use crate::native::state::FsState;
use crate::native::wide::{self, STATUS_SUCCESS};
use crate::virtual_tree::TreeFile;

// WinFsp aygıt adını kendisi seçer: disk birimi için `WinFsp.Disk`.
// (`Prefix` doluysa ağ birimi olarak `WinFsp.Net` kullanılır.)
const DEVICE: &str = "WinFsp.Disk";

pub struct NativeHost {
    file_system: *mut FSP_FILE_SYSTEM,
    // Tablo ve parametreler, WinFsp yaşadığı sürece bellekte kalmalı.
    _interface: Box<FSP_FILE_SYSTEM_INTERFACE>,
    _params: Box<FSP_FSCTL_VOLUME_PARAMS>,
    _state: Arc<FsState>,
    _device: Vec<u16>,
    mount_point: Vec<u16>,
}

unsafe impl Send for NativeHost {}

impl NativeHost {
    pub fn mount(
        root: PathBuf,
        letter: &str,
        remote: Arc<Mutex<Vec<TreeFile>>>,
        gateway: Arc<Mutex<Option<(u16, String)>>>,
    ) -> Result<Self, String> {
        dll::prepare()?;
        dll::load()?;
        let params = params::build("TeleDrive");
        let interface = interface::build();
        let state = Arc::new(FsState::new(root, remote, gateway));
        crate::native::state::install(state.clone());
        let device = wide::wide(OsStr::new(DEVICE));
        let mount_point = wide::wide(OsStr::new(&format!("{}:", letter.trim_end_matches(':'))));

        let mut file_system: *mut FSP_FILE_SYSTEM = std::ptr::null_mut();
        let created = unsafe {
            FspFileSystemCreate(
                device.as_ptr() as *mut u16,
                &*params,
                &*interface,
                &mut file_system,
            )
        };
        if created != STATUS_SUCCESS {
            return Err(format!("FspFileSystemCreate başarısız: {:#x}", created));
        }

        unsafe {
            // UserContext: WinFsp bunu her callback'e taşır. Global durum
            // kullanıyoruz ama alanın dolu olması sürücünün kurulumunu tamamlar.
            (*file_system).UserContext = Arc::as_ptr(&state) as *mut std::ffi::c_void;
            FspFileSystemSetOperationGuardStrategyF(
                file_system,
                FSP_FILE_SYSTEM_OPERATION_GUARD_STRATEGY_FSP_FILE_SYSTEM_OPERATION_GUARD_STRATEGY_COARSE,
            );

            // C örneğinde bağlama önce, dispatcher sonra; fakat Windows birimi
            // ancak dispatcher çalışırken tanıyor. Dispatcher'ı önce başlatıp
            // ardından bağlıyoruz.
            let started = FspFileSystemStartDispatcher(file_system, 0);
            if started != STATUS_SUCCESS {
                FspFileSystemDelete(file_system);
                return Err(format!("Dispatcher başlatılamadı: {:#x}", started));
            }
            let mounted = FspFileSystemSetMountPoint(file_system, mount_point.as_ptr() as *mut u16);
            if mounted != STATUS_SUCCESS {
                FspFileSystemStopDispatcher(file_system);
                FspFileSystemDelete(file_system);
                return Err(format!("Mount noktası ayarlanamadı: {:#x}", mounted));
            }
        }

        Ok(Self {
            file_system,
            _interface: interface,
            _params: params,
            _state: state,
            _device: device,
            mount_point,
        })
    }

    pub fn mount_label(&self) -> String {
        String::from_utf16_lossy(&self.mount_point[..self.mount_point.len().saturating_sub(1)])
    }

    pub fn unmount(&mut self) {
        if self.file_system.is_null() {
            return;
        }
        unsafe {
            FspFileSystemStopDispatcher(self.file_system);
            FspFileSystemRemoveMountPoint(self.file_system);
            FspFileSystemDelete(self.file_system);
        }
        self.file_system = std::ptr::null_mut();
    }
}

impl Drop for NativeHost {
    fn drop(&mut self) {
        self.unmount();
    }
}
