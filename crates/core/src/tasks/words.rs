use super::Every;
use crate::templates::{DAYS, MONTHS};
use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use vibenote_lang::{many, t};

pub const WEEK: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub fn month_label(day: Date) -> String {
    format!("{} {}", t(MONTHS[day.month() as usize - 1]), day.year())
}

pub fn day_label(day: Date, today: Date) -> String {
    let near = |by: i64| today.checked_add(by.days()).ok();
    if day == today {
        return t("Today").into();
    }
    if Some(day) == near(1) {
        return t("Tomorrow").into();
    }
    if Some(day) == near(-1) {
        return t("Yesterday").into();
    }
    if day > today && near(7).is_some_and(|end| day < end) {
        return t(DAYS[day.weekday().to_monday_zero_offset() as usize]).into();
    }
    let month = t(MONTHS[day.month() as usize - 1]);
    let year = if day.year() == today.year() { String::new() } else { format!(" {}", day.year()) };
    if vibenote_lang::code() == "de" { format!("{}. {month}{year}", day.day()) } else { format!("{month} {}{year}", day.day()) }
}

pub fn bell_label(when: DateTime, today: Date) -> String {
    format!("{}, {}", day_label(when.date(), today), when.strftime("%H:%M"))
}

pub fn every_label(every: Every) -> String {
    match every {
        Every::Day(count) => many(count as usize, "every day", "every {} days"),
        Every::Week(count) => many(count as usize, "every week", "every {} weeks"),
        Every::Month(count) => many(count as usize, "every month", "every {} months"),
        Every::Year(count) => many(count as usize, "every year", "every {} years"),
        Every::Workday => t("Monday to Friday").into(),
    }
}
