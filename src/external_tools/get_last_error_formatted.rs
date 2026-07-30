#![allow(dead_code)]

use windows::core::PWSTR;
use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::Foundation::{GetLastError, LocalFree, HLOCAL};
use windows::Win32::System::Diagnostics::Debug::{
    FormatMessageW, FORMAT_MESSAGE_ALLOCATE_BUFFER, FORMAT_MESSAGE_FROM_SYSTEM,
    FORMAT_MESSAGE_IGNORE_INSERTS,
};

pub fn get_last_error_formatted() -> String {
    let error = unsafe { GetLastError() };

    format_win32_error(error)
}

pub fn format_win32_error(error: WIN32_ERROR) -> String {
    unsafe {
        let mut buffer = PWSTR::null();

        let len = FormatMessageW(
            FORMAT_MESSAGE_ALLOCATE_BUFFER
                | FORMAT_MESSAGE_FROM_SYSTEM
                | FORMAT_MESSAGE_IGNORE_INSERTS,
            None,
            error.0,
            0,
            PWSTR((&mut buffer.0) as *mut _ as *mut u16),
            0,
            None,
        );

        if len == 0 {
            return format!("Unknown error {}", error.0);
        }

        let text = String::from_utf16_lossy(std::slice::from_raw_parts(buffer.0, len as usize));
        LocalFree(Some(HLOCAL(buffer.0 as _)));

        text.trim_end().to_string()
    }
}
