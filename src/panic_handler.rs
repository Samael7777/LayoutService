use std::fs::File;
use std::io::Write;
use std::panic;
use crate::log_tools::current_time;

pub fn install_panic_handler() {
    panic::set_hook(Box::new(move |info| {
        let time = current_time();
        let location = info.location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "unknown location".to_string());

        let payload = info.payload();
        let msg = payload.downcast_ref::<&str>().copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("<non-string panic payload>");
        let log_string = format!("[{}]PANIC at {}: {}", time, location, msg);
        
        let exe_dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
        let filename = format!("[{0}]_CRASH.txt", time.as_str());
        let log_path = exe_dir.join(filename);
        let mut file = File::options().create(true).append(true).open(log_path).unwrap();
        file.write_all(log_string.as_bytes()).unwrap();
    }));
}