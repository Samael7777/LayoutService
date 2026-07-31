use windows::Win32::System::Registry::{HKEY, RegCloseKey};

/// RAII-обёртка над открытым HKEY. В отличие от HWND, у registry-хендлов
/// нет thread-affinity — RegOpenKeyExW/RegNotifyChangeKeyValue/RegCloseKey
/// можно вызывать с любого потока на один и тот же хэндл (задокументировано MS).
pub struct AutoRegKey(pub HKEY);

impl AutoRegKey {
    pub fn handle(&self) -> HKEY {
        self.0
    }
}

unsafe impl Send for AutoRegKey {}
unsafe impl Sync for AutoRegKey {}

impl Drop for AutoRegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}