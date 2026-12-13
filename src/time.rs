//! Local civil time without chrono: `Date`, `TimeOfDay`, `LocalDateTime`, `Weekday` and the `Clock` seam.
//! All values are naive local time (what `GetLocalTime` returns); persisted as strings.
//! The Win32 clock lives in `win::SystemClock`, so this module stays free of Win32.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::fmt;

/// Minutes since 1970-01-01 00:00 local (naive; no time zone).
pub type Minutes = i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    /// Validated constructor.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        ((1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month)).then_some(Date { year, month, day })
    }

    /// Strict `YYYY-MM-DD`.
    pub fn parse(s: &str) -> Option<Date> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let year = s[0..4].parse().ok()?;
        let month = s[5..7].parse().ok()?;
        let day = s[8..10].parse().ok()?;
        Date::new(year, month, day)
    }

    /// Days since 1970-01-01 (days-from-civil, proleptic Gregorian).
    pub fn to_days(self) -> i64 {
        let m = self.month as i64;
        let y = self.year as i64 - i64::from(m <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Date {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Date { year, month, day }
    }

    pub fn weekday(self) -> Weekday {
        Weekday::from_index((self.to_days() + 3).rem_euclid(7) as u8)
    }

    pub fn add_days(self, n: i64) -> Date {
        Date::from_days(self.to_days() + n)
    }

    /// `later - self` in days (negative when `later` is earlier).
    pub fn days_until(self, later: Date) -> i64 {
        later.to_days() - self.to_days()
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl TryFrom<String> for Date {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Date::parse(&s).ok_or_else(|| format!("invalid date \"{s}\", expected YYYY-MM-DD"))
    }
}

impl From<Date> for String {
    fn from(d: Date) -> String {
        d.to_string()
    }
}

/// Serialized exactly as the config uses it: "Mon" .. "Sun".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];

    /// Monday = 0.
    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(i: u8) -> Weekday {
        Weekday::ALL[(i % 7) as usize]
    }

    pub fn is_weekend(self) -> bool {
        matches!(self, Weekday::Sat | Weekday::Sun)
    }
}

/// Minutes since local midnight, 0..1440. Serialized as "HH:MM".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay(pub u16);

impl TimeOfDay {
    pub const MIDNIGHT: TimeOfDay = TimeOfDay(0);

    pub const fn hm(hour: u16, minute: u16) -> TimeOfDay {
        TimeOfDay(hour * 60 + minute)
    }

    /// Strict `HH:MM`, 00:00..=23:59.
    pub fn parse(s: &str) -> Option<TimeOfDay> {
        let (h, m) = s.split_once(':')?;
        if h.len() != 2 || m.len() != 2 {
            return None;
        }
        let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
        (h < 24 && m < 60).then_some(TimeOfDay::hm(h, m))
    }

    pub fn hour(self) -> u16 {
        self.0 / 60
    }

    pub fn minute(self) -> u16 {
        self.0 % 60
    }

    pub fn minutes(self) -> u16 {
        self.0
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        TimeOfDay::parse(&s).ok_or_else(|| format!("invalid time \"{s}\", expected HH:MM"))
    }
}

impl From<TimeOfDay> for String {
    fn from(t: TimeOfDay) -> String {
        t.to_string()
    }
}

/// Naive local date-time, second precision. Ordering is chronological. Serialized as `YYYY-MM-DDTHH:MM:SS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LocalDateTime {
    pub date: Date,
    pub time: TimeOfDay,
    pub second: u8,
}

impl LocalDateTime {
    pub const fn new(date: Date, time: TimeOfDay, second: u8) -> LocalDateTime {
        LocalDateTime { date, time, second }
    }

    pub fn parse(s: &str) -> Option<LocalDateTime> {
        let (d, rest) = s.split_once('T')?;
        let (hm, sec) = rest.rsplit_once(':')?;
        let second: u8 = if sec.len() == 2 { sec.parse().ok()? } else { return None };
        (second < 60).then_some(())?;
        Some(LocalDateTime::new(Date::parse(d)?, TimeOfDay::parse(hm)?, second))
    }

    /// Minutes since the local epoch (seconds truncated).
    pub fn to_minutes(self) -> Minutes {
        self.date.to_days() * 1440 + self.time.0 as i64
    }

    /// Second 0 of that minute.
    pub fn from_minutes(m: Minutes) -> LocalDateTime {
        LocalDateTime::new(Date::from_days(m.div_euclid(1440)), TimeOfDay(m.rem_euclid(1440) as u16), 0)
    }

    fn to_seconds(self) -> i64 {
        self.to_minutes() * 60 + self.second as i64
    }

    fn from_seconds(s: i64) -> LocalDateTime {
        let mut t = LocalDateTime::from_minutes(s.div_euclid(60));
        t.second = s.rem_euclid(60) as u8;
        t
    }

    /// Keeps the seconds.
    pub fn add_minutes(self, m: i64) -> LocalDateTime {
        self.add_seconds(m * 60)
    }

    pub fn add_seconds(self, s: i64) -> LocalDateTime {
        LocalDateTime::from_seconds(self.to_seconds() + s)
    }

    /// `later - self` in whole seconds (negative when `later` is earlier).
    pub fn seconds_until(self, later: LocalDateTime) -> i64 {
        later.to_seconds() - self.to_seconds()
    }

    /// Whole minutes of `seconds_until`, truncated toward zero.
    pub fn minutes_until(self, later: LocalDateTime) -> i64 {
        self.seconds_until(later) / 60
    }

    /// Same date at `time`, second 0.
    pub fn at(date: Date, time: TimeOfDay) -> LocalDateTime {
        LocalDateTime::new(date, time, 0)
    }
}

impl fmt::Display for LocalDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}:{:02}", self.date, self.time, self.second)
    }
}

impl TryFrom<String> for LocalDateTime {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        LocalDateTime::parse(&s).ok_or_else(|| format!("invalid date-time \"{s}\", expected YYYY-MM-DDTHH:MM:SS"))
    }
}

impl From<LocalDateTime> for String {
    fn from(t: LocalDateTime) -> String {
        t.to_string()
    }
}

/// Injected clock: the core never reads the system time itself. The shell's implementation is `win::SystemClock`.
pub trait Clock {
    fn now(&self) -> LocalDateTime;
    /// Monotonic milliseconds since process start, unaffected by `WM_TIMECHANGE`.
    fn monotonic_ms(&self) -> u64;
}

/// Test clock; `advance_ms` moves both the wall clock and the monotonic clock.
pub struct FakeClock {
    pub now: Cell<LocalDateTime>,
    pub mono_ms: Cell<u64>,
}

impl FakeClock {
    pub fn new(now: LocalDateTime) -> FakeClock {
        FakeClock { now: Cell::new(now), mono_ms: Cell::new(0) }
    }

    pub fn set(&self, now: LocalDateTime) {
        self.now.set(now)
    }

    /// The wall clock moves by whole seconds crossed on the monotonic clock, so sub-second steps accumulate.
    pub fn advance_ms(&self, ms: u64) {
        let before = self.mono_ms.get();
        let after = before + ms;
        self.mono_ms.set(after);
        self.now.set(self.now.get().add_seconds((after / 1000 - before / 1000) as i64));
    }
}

impl Clock for FakeClock {
    fn now(&self) -> LocalDateTime {
        self.now.get()
    }

    fn monotonic_ms(&self) -> u64 {
        self.mono_ms.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_round_trip() {
        let t = LocalDateTime::parse("2027-02-28T08:05:09").unwrap();
        assert_eq!(t.to_string(), "2027-02-28T08:05:09");
        assert!(Date::parse("2027-02-29").is_none());
        assert!(TimeOfDay::parse("24:00").is_none());
        assert_eq!(TimeOfDay::parse("17:30"), Some(TimeOfDay::hm(17, 30)));
    }

    fn d(y: i32, m: u8, day: u8) -> Date {
        Date::new(y, m, day).unwrap()
    }

    #[test]
    fn civil_days_round_trip_and_known_values() {
        assert_eq!(d(1970, 1, 1).to_days(), 0);
        assert_eq!(d(2000, 3, 1).to_days(), 11_017);
        assert_eq!(Date::from_days(-1), d(1969, 12, 31));
        for n in -800_000..800_000i64 {
            if n % 997 == 0 {
                assert_eq!(Date::from_days(n).to_days(), n);
            }
        }
        assert_eq!(d(2024, 2, 28).add_days(1), d(2024, 2, 29));
        assert_eq!(d(2027, 12, 31).add_days(1), d(2028, 1, 1));
        assert_eq!(d(2027, 1, 1).days_until(d(2026, 12, 31)), -1);
    }

    #[test]
    fn weekdays() {
        assert_eq!(d(1970, 1, 1).weekday(), Weekday::Thu);
        assert_eq!(d(2027, 1, 1).weekday(), Weekday::Fri);
        assert_eq!(d(2026, 12, 14).weekday(), Weekday::Mon);
        assert_eq!(d(1969, 12, 28).weekday(), Weekday::Sun);
    }

    #[test]
    fn minute_and_second_arithmetic() {
        let t = LocalDateTime::new(d(2026, 12, 31), TimeOfDay::hm(23, 59), 30);
        assert_eq!(t.add_seconds(30), LocalDateTime::new(d(2027, 1, 1), TimeOfDay::MIDNIGHT, 0));
        assert_eq!(t.add_minutes(2).to_string(), "2027-01-01T00:01:30");
        assert_eq!(t.seconds_until(t.add_minutes(-1)), -60);
        assert_eq!(t.minutes_until(t.add_seconds(119)), 1);
        assert_eq!(LocalDateTime::from_minutes(t.to_minutes()).second, 0);
    }

    #[test]
    fn fake_clock_accumulates_sub_second_steps() {
        let c = FakeClock::new(LocalDateTime::new(d(2027, 3, 1), TimeOfDay::hm(9, 0), 0));
        c.advance_ms(600);
        c.advance_ms(600);
        assert_eq!(c.now().second, 1);
        assert_eq!(c.monotonic_ms(), 1200);
    }
}
