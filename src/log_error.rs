use std::io::Write;
use std::fs::File;
use std::panic::Location;
use crate::log_tools::current_time;

pub trait Logger: Send + Sync {
    fn log_error(&mut self, msg: &str);
}

pub struct FileLogger {
    file: File,
}

impl FileLogger {
    pub fn new(filename: &str) -> FileLogger {
        let exe_dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
        let log_path = exe_dir.join(filename);
        let file =  File::options().create(true).append(true).open(log_path).unwrap();
        FileLogger { file }
    }
}

impl Logger for FileLogger {
    #[track_caller]
    fn log_error(&mut self, msg: &str) {
        let loc = Location::caller();
        let time = current_time();
        let log_msg = format!(
            r"[{0}] [{1}, line: {2}, pos: {3}] ERROR: {4}",
            time,
            loc.file(),
            loc.line(),
            loc.column(),
            msg
        );

       self.file.write_all(log_msg.as_bytes()).unwrap();
    }
}
