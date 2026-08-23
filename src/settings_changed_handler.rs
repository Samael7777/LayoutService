use std::sync::{Arc, Mutex};
use crate::external_tools::get_last_error_formatted::get_last_error_formatted;
use crate::settings::Settings;

pub fn settings_changed_handler (settings_arc: Arc<Mutex<Settings>>) -> Result<(), String>
{
    let mut settings = settings_arc.lock().unwrap();
    if settings.load().is_err(){
        let err = format!("Failed to load settings: {:?}", get_last_error_formatted());
        return Err(err);
    };
    
    Ok(())
}