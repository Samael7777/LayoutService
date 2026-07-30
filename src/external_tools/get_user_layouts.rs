use std::ptr::null_mut;
use libloading::{AsSymbolName, Library, Symbol};
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;

#[cfg(debug_assertions)]
const TOOLS_DLL : &str = r"d:\Repos\.Rust\LayoutSwitcher\LayoutTools\target\release\LayoutTools.dll";

#[cfg(not(debug_assertions))]
const TOOLS_DLL : &str = r"LayoutTools.dll";

pub fn get_user_layouts() -> Result<Vec<u32>, String>{
    unsafe {
        let Ok(lib) = Library::new(TOOLS_DLL) else {
            return Err(get_last_error_formatted());
        };

        if let Ok(modern_layouts) = get_user_layouts_external(&lib, b"GetUserLayouts\0") {
            return Ok(modern_layouts);
        }

        get_user_layouts_external(&lib, b"GetUserLayoutsLegacy\0")
    }
}

unsafe fn get_user_layouts_external(lib: &Library, func_name : impl AsSymbolName) -> Result<Vec<u32>, String> {
    let get_layouts : Symbol<unsafe extern "C" fn(*mut u32, i32) -> i32> = lib.get(func_name).unwrap();

    let len = unsafe { get_layouts(null_mut(), 0) };
    if len == -1 {
        return Err(get_last_error_formatted());
    }
    let mut buffer: Vec<u32> = Vec::with_capacity(len as usize);
    let written = unsafe { get_layouts(buffer.as_mut_ptr(), len) };
    if written == -1 {
        return Err(get_last_error_formatted());
    }
    if written == 0 {
        return Err("No user layouts found.".to_string());
    }
    if written > len {
        return Err("User layouts list changed between calls.".to_string());
    }

    unsafe { buffer.set_len(written as _) };

    Ok(buffer)
}