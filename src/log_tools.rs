use time::{format_description, OffsetDateTime};

pub fn current_time() -> String {
    let format = format_description::parse_borrowed::<3>("[year]-[month]-[day] [hour]:[minute]:[second]").unwrap();

    OffsetDateTime::now_local().unwrap().format(&format).unwrap()
}