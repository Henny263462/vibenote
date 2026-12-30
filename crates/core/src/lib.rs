pub mod calc;
pub mod cards;
pub mod chart;
pub mod diagram;
pub mod export;
pub mod files;
pub mod ids;
pub mod index;
pub mod ink;
pub mod markdown;
pub mod marks;
pub mod math;
pub mod model;
pub mod names;
pub mod page;
pub mod refs;
pub mod search;
pub mod sheet;
pub mod slides;
pub mod tasks;
pub mod templates;
pub mod text;
pub mod vault;

use jiff::{Zoned, tz::TimeZone};

pub fn day_of(second: i64) -> String {
    let when = jiff::Timestamp::from_second(second).unwrap_or_default();
    when.to_zoned(zone()).strftime(vibenote_lang::t("%Y-%m-%d")).to_string()
}

pub fn zone() -> TimeZone {
    TimeZone::system()
}

pub fn day() -> String {
    Zoned::now().strftime(vibenote_lang::t("%Y-%m-%d")).to_string()
}

pub fn clock() -> String {
    Zoned::now().strftime("%H:%M").to_string()
}

pub fn stamp() -> String {
    Zoned::now().strftime("%Y-%m-%d %H-%M-%S").to_string()
}

pub fn now() -> Zoned {
    Zoned::now()
}
