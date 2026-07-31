use std::io::Write;
use std::fs::File;
use std::panic::Location;
use time::{format_description, OffsetDateTime};
use crate::constants::LOG_FILE_NAME;

#[track_caller]
pub fn log_error(error: &str) {
    let loc = Location::caller();
    let time = current_time();
    let log_msg = format!(
        r"[{0}] [{1}, line: {2}, pos: {3}] ERROR: {4}",
        time,
        loc.file(),
        loc.line(),
        loc.column(),
        error
    );

    let mut file = File::options().create(true).append(true).open(LOG_FILE_NAME).unwrap();
    writeln!(&mut file, "{}", log_msg).unwrap();
}

fn current_time() -> String {
    let format = format_description::parse_borrowed::<3>("[year]-[month]-[day] [hour]:[minute]:[second]").unwrap();

    OffsetDateTime::now_local().unwrap().format(&format).unwrap()
}
