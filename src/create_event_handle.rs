use windows::core::PCWSTR;
use windows::Win32::System::Threading::CreateEventW;
use crate::auto_handle::AutoHandle;
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;

pub fn create_event_handle(init_state: bool, is_manual_reset : bool) -> Result<AutoHandle, String> {
    let Ok(handle_raw) = (unsafe {CreateEventW(None, is_manual_reset, init_state, PCWSTR::null())}) else {
        return Err(get_last_error_formatted());
    };

    Ok(AutoHandle::new(handle_raw))
}