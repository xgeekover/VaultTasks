//! 반복 규칙 (Tasks 플러그인 `🔁 every …` 의 흔한 형태만).
//!
//! 지원: `every day`, `every 3 days`, `every week`, `every 2 weeks`, `every month`, `every year`,
//! 끝에 `when done` 이 붙으면 완료한 날 기준. `every weekday`, `every week on Monday` 같은
//! 나머지 형태는 알아보지 못하며, 그때는 완료만 하고 다음 할 일은 만들지 않는다(화면에 알림).

use chrono::{Days, Months, NaiveDate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub every: u32,
    pub unit: Unit,
    pub when_done: bool,
}

pub fn parse_rule(s: &str) -> Option<Rule> {
    let s = s.trim().to_ascii_lowercase();
    let (s, when_done) = match s.strip_suffix("when done") {
        Some(rest) => (rest.trim().to_string(), true),
        None => (s, false),
    };
    let mut words = s.split_whitespace();
    if words.next()? != "every" {
        return None;
    }
    let mut w = words.next()?;
    let mut every = 1;
    if let Ok(n) = w.parse::<u32>() {
        if n == 0 || n > 1000 {
            return None;
        }
        every = n;
        w = words.next()?;
    }
    let unit = match w {
        "day" | "days" => Unit::Day,
        "week" | "weeks" => Unit::Week,
        "month" | "months" => Unit::Month,
        "year" | "years" => Unit::Year,
        _ => return None,
    };
    if words.next().is_some() {
        return None;
    }
    Some(Rule { every, unit, when_done })
}

/// 규칙만큼 한 번 넘긴 날짜. 달·해는 말일을 넘지 않게 맞춘다 (1월 31일 + 1달 = 2월 28/29일).
pub fn advance(d: NaiveDate, r: Rule) -> Option<NaiveDate> {
    match r.unit {
        Unit::Day => d.checked_add_days(Days::new(u64::from(r.every))),
        Unit::Week => d.checked_add_days(Days::new(u64::from(r.every) * 7)),
        Unit::Month => d.checked_add_months(Months::new(r.every)),
        Unit::Year => d.checked_add_months(Months::new(r.every.checked_mul(12)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn parses_common_rules() {
        assert_eq!(parse_rule("every day"), Some(Rule { every: 1, unit: Unit::Day, when_done: false }));
        assert_eq!(parse_rule("Every 2 Weeks"), Some(Rule { every: 2, unit: Unit::Week, when_done: false }));
        assert_eq!(parse_rule("every month when done"), Some(Rule { every: 1, unit: Unit::Month, when_done: true }));
        assert_eq!(parse_rule("every week on Monday"), None);
        assert_eq!(parse_rule("every weekday"), None);
        assert_eq!(parse_rule("every 0 days"), None);
    }

    #[test]
    fn advances_and_clamps_month_end() {
        let m = parse_rule("every month").unwrap();
        assert_eq!(advance(d("2027-01-31"), m), Some(d("2027-02-28")));
        assert_eq!(advance(d("2026-12-17"), parse_rule("every 2 weeks").unwrap()), Some(d("2026-12-31")));
        assert_eq!(advance(d("2028-02-29"), parse_rule("every year").unwrap()), Some(d("2029-02-28")));
    }
}
