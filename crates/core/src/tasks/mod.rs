mod signs;
mod speak;
mod words;

pub use signs::{Sign, clean, plan_of, signs, write};
pub use speak::speak;
pub use words::{WEEK, bell_label, day_label, every_label, month_label};

use jiff::ToSpan;
use jiff::civil::Weekday;
pub use jiff::civil::{Date, DateTime, Time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Day(i64),
    Week(i64),
    Month(i64),
    Year(i64),
    Workday,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub due: Option<Date>,
    pub bell: Option<DateTime>,
    pub every: Option<Every>,
    pub high: i8,
}

pub fn moment(when: DateTime) -> Option<i64> {
    Some(when.to_zoned(jiff::tz::TimeZone::system()).ok()?.timestamp().as_second())
}

pub fn shift(day: Date, by: i64) -> Date {
    day.checked_add(by.days()).unwrap_or(day)
}

impl Every {
    fn after(self, day: Date) -> Date {
        let next = match self {
            Self::Day(count) => day.checked_add(count.days()),
            Self::Week(count) => day.checked_add(count.weeks()),
            Self::Month(count) => day.checked_add(count.months()),
            Self::Year(count) => day.checked_add(count.years()),
            Self::Workday => {
                let days = match day.weekday() {
                    Weekday::Friday => 3,
                    Weekday::Saturday => 2,
                    _ => 1,
                };
                day.checked_add(days.days())
            }
        };
        next.unwrap_or(day)
    }
}

impl Plan {
    pub fn day(&self) -> Option<Date> {
        self.due.or(self.bell.map(DateTime::date))
    }

    pub fn next(&self, today: Date) -> Option<Self> {
        let (every, old) = (self.every?, self.day().unwrap_or(today));
        let mut new = every.after(old);
        while new < today && every.after(new) > new {
            new = every.after(new);
        }
        let shift = new - old;
        Some(Self {
            due: (self.due.is_some() || self.bell.is_none()).then_some(new),
            bell: self.bell.and_then(|bell| bell.checked_add(shift).ok()),
            ..*self
        })
    }
}

#[cfg(test)]
mod tests;
