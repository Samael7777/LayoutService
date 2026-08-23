use windows::core::{w, PCWSTR};
use windows::Win32::UI::WindowsAndMessaging::WM_USER;

pub const WM_INVOKE: u32 = WM_USER + 101;
pub const LOG_FILE_NAME: &str = "error.log";
pub const MESSAGE_WND_NAME: PCWSTR = w!("Layout service message window");
pub const SETTINGS_REG_KEY: &str = r"Software\Phoenix Tools\Layout Service";
pub const LAYOUTS_REG_KEY: &str = r"Layouts";
pub const HOTKEY_REG_KEY: &str = r"Hotkey combination";
pub const LANG_PROFILE_KEY: &str = r"Control Panel\International\User Profile";
pub const LANG_PROFILE_LEGACY_KEY: &str = r"Keyboard Layout";