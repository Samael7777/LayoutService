// panic_hook.rs
use std::panic;
use crate::log_error::log_error;

pub fn install_panic_handler() {
    panic::set_hook(Box::new(|info| {
        let location = info.location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "unknown location".to_string());

        let payload = info.payload();
        let msg = payload.downcast_ref::<&str>().copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");

        log_error(&format!("PANIC at {}: {}", location, msg));
    }));
}