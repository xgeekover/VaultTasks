//! 마감 알림 일정 계산 (순수 함수). 앱은 이 결과로 OS 알림을 띄우고, 띄운 키를 기록해 두었다가
//! 다음 계산에 넘겨 같은 알림이 두 번 뜨지 않게 한다.
//!
//! - 날짜만 있는 할 일: `days_before` 의 각 날(0 = 당일)에 `at_time` 시각.
//! - 시각까지 있는 할 일(`⏰`): `days_before` 중 1일 이상인 날의 `at_time`, 그리고 `minutes_before`
//!   의 각 분 전(0 = 마감 시각).
//! - 지난 할 일: `overdue_daily` 이면 마감 다음 날부터 매일 `at_time` 에 한 번.
//! - 컴퓨터가 꺼져 있던 동안 지나간 알림은 `catch_up_hours` 안이면 켜자마자 띄운다. 단 "…전" 알림은
//!   마감이 이미 지났으면 띄우지 않는다 (지난 알림이 대신 알린다).

use std::sync::LazyLock;

use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::model::Task;
use crate::util::parse_hm;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReminderSettings {
    pub enabled: bool,
    pub days_before: Vec<u32>,
    /// `"09:00"`
    pub at_time: String,
    pub minutes_before: Vec<u32>,
    pub overdue_daily: bool,
    pub catch_up_hours: u32,
}

impl Default for ReminderSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            days_before: vec![1, 0],
            at_time: "09:00".into(),
            minutes_before: vec![30, 0],
            overdue_daily: true,
            catch_up_hours: 12,
        }
    }
}

impl ReminderSettings {
    /// 손으로 고친 값도 앱을 망가뜨리지 않게 정리한다.
    pub fn sanitize(&mut self) {
        self.days_before.retain(|d| *d <= 30);
        self.days_before.sort_unstable_by(|a, b| b.cmp(a));
        self.days_before.dedup();
        self.days_before.truncate(6);
        self.minutes_before.retain(|m| *m <= 24 * 60);
        self.minutes_before.sort_unstable_by(|a, b| b.cmp(a));
        self.minutes_before.dedup();
        self.minutes_before.truncate(6);
        if parse_hm(&self.at_time).is_none() {
            self.at_time = "09:00".into();
        }
        self.catch_up_hours = self.catch_up_hours.clamp(1, 72);
    }

    fn time(&self) -> NaiveTime {
        parse_hm(&self.at_time).unwrap_or(NaiveTime::from_hms_opt(9, 0, 0).unwrap())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum AlertKind {
    DaysBefore { days: u32 },
    MinutesBefore { minutes: u32 },
    Overdue { days: i64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    /// 기록용 키 (할 일 키 + 종류)
    pub key: String,
    pub task_id: String,
    pub text: String,
    pub due: NaiveDate,
    #[serde(with = "crate::model::hm_opt")]
    pub due_time: Option<NaiveTime>,
    pub kind: AlertKind,
    pub at: NaiveDateTime,
}

/// 할 일 하나의 알림 시각들 (오늘 기준 지난 알림 포함)
pub fn triggers(task: &Task, s: &ReminderSettings, today: NaiveDate) -> Vec<(String, NaiveDateTime, AlertKind)> {
    let mut out = Vec::new();
    let Some(due) = task.due else { return out };
    let at = s.time();
    for d in &s.days_before {
        if task.due_time.is_some() && *d == 0 {
            continue;
        }
        if let Some(day) = due.checked_sub_days(Days::new(u64::from(*d))) {
            out.push((format!("{}|d{d}", task.key), day.and_time(at), AlertKind::DaysBefore { days: *d }));
        }
    }
    if let Some(due_at) = task.due_at() {
        for m in &s.minutes_before {
            out.push((
                format!("{}|m{m}", task.key),
                due_at - TimeDelta::minutes(i64::from(*m)),
                AlertKind::MinutesBefore { minutes: *m },
            ));
        }
    }
    if s.overdue_daily && today > due {
        let days = (today - due).num_days();
        out.push((format!("{}|o{today}", task.key), today.and_time(at), AlertKind::Overdue { days }));
    }
    out
}

/// 지금 띄워야 할 알림. `already_sent(key)` 가 참이면 건너뛴다.
pub fn pending(tasks: &[Task], now: NaiveDateTime, s: &ReminderSettings, already_sent: impl Fn(&str) -> bool) -> Vec<Alert> {
    let mut out = Vec::new();
    if !s.enabled {
        return out;
    }
    let window = TimeDelta::hours(i64::from(s.catch_up_hours.max(1)));
    let today = now.date();
    for t in tasks.iter().filter(|t| t.state.is_active()) {
        let Some(due) = t.due else { continue };
        // "…전" 알림의 마감선: 시각이 있으면 그 시각, 날짜만 있으면 그날이 끝날 때
        let deadline = t.due_at().unwrap_or_else(|| (due + Days::new(1)).and_time(NaiveTime::MIN));
        for (key, at, kind) in triggers(t, s, today) {
            if at > now || now - at > window || already_sent(&key) {
                continue;
            }
            let before = !matches!(kind, AlertKind::Overdue { .. });
            let is_due_moment = matches!(kind, AlertKind::MinutesBefore { minutes: 0 });
            if before && !is_due_moment && now >= deadline {
                continue;
            }
            out.push(Alert { key, task_id: t.id.clone(), text: plain(&t.text), due, due_time: t.due_time, kind, at });
        }
    }
    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.text.cmp(&b.text)));
    out
}

/// 알림 한 개의 (제목, 본문)
pub fn message(a: &Alert, lang: &str) -> (String, String) {
    let en = lang.starts_with("en");
    let label = match a.kind {
        AlertKind::DaysBefore { days: 0 } => if en { "Due today".to_string() } else { "오늘 마감".to_string() },
        AlertKind::DaysBefore { days: 1 } => if en { "Due tomorrow".to_string() } else { "내일 마감".to_string() },
        AlertKind::DaysBefore { days } => if en { format!("Due in {days} days") } else { format!("{days}일 뒤 마감") },
        AlertKind::MinutesBefore { minutes: 0 } => if en { "Due now".to_string() } else { "지금 마감".to_string() },
        AlertKind::MinutesBefore { minutes } => {
            let (h, m) = (minutes / 60, minutes % 60);
            match (en, h, m) {
                (true, 0, m) => format!("Due in {m} min"),
                (true, h, 0) => format!("Due in {h} h"),
                (true, h, m) => format!("Due in {h} h {m} min"),
                (false, 0, m) => format!("{m}분 뒤 마감"),
                (false, h, 0) => format!("{h}시간 뒤 마감"),
                (false, h, m) => format!("{h}시간 {m}분 뒤 마감"),
            }
        }
        AlertKind::Overdue { days } => {
            if en {
                format!("Overdue by {days} day{}", if days == 1 { "" } else { "s" })
            } else {
                format!("마감 {days}일 지남")
            }
        }
    };
    let when = match a.due_time {
        Some(t) => format!("{} {}", a.due.format("%m/%d"), t.format("%H:%M")),
        None => a.due.format("%m/%d").to_string(),
    };
    (format!("VaultTasks · {label}"), format!("{}\n{when}", a.text))
}

/// 한꺼번에 여러 개면 하나로 묶는다.
pub fn summary(alerts: &[Alert], lang: &str) -> (String, String) {
    let en = lang.starts_with("en");
    let n = alerts.len();
    let title = if en { format!("VaultTasks · {n} reminders") } else { format!("VaultTasks · 마감 알림 {n}개") };
    let mut lines: Vec<String> = alerts.iter().take(3).map(|a| format!("• {}", a.text)).collect();
    if n > 3 {
        lines.push(if en { format!("and {} more", n - 3) } else { format!("외 {}개", n - 3) });
    }
    (title, lines.join("\n"))
}

static WIKI_ALIAS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]|]*\|([^\]]*)\]\]").unwrap());
static WIKI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]*)\]\]").unwrap());
static MDLINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]\([^)]*\)").unwrap());
static MARKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*|__|==|~~|`").unwrap());

/// 알림에 넣을 평문: 링크는 보이는 글자만, 강조 기호는 뺀다.
pub fn plain(text: &str) -> String {
    let s = WIKI_ALIAS.replace_all(text, "$1");
    let s = WIKI.replace_all(&s, |c: &regex::Captures| {
        let target = &c[1];
        target.rsplit('/').next().unwrap_or(target).split('#').next().unwrap_or(target).to_string()
    });
    let s = MDLINK.replace_all(&s, "$1");
    MARKS.replace_all(&s, "").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::VaultSpec;

    fn task(line: &str) -> Task {
        let docs = crate::parse::parse_document(line, None);
        let v = VaultSpec::new("/v");
        crate::scan::tests_support::to_task(&v, &docs[0])
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn date_only_schedule() {
        let t = task("- [ ] 보고서 📅 2026-12-20");
        let s = ReminderSettings::default();
        let none = |_: &str| false;
        assert!(pending(std::slice::from_ref(&t), at("2026-12-19 08:59"), &s, none).is_empty());
        let a = pending(std::slice::from_ref(&t), at("2026-12-19 09:00"), &s, none);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, AlertKind::DaysBefore { days: 1 });
        assert_eq!(message(&a[0], "ko").0, "VaultTasks · 내일 마감");
        // 당일 아침, 컴퓨터를 오후에 켜도 (12시간 안) 띄운다
        let a = pending(std::slice::from_ref(&t), at("2026-12-20 15:00"), &s, none);
        assert_eq!(a.iter().map(|x| x.kind).collect::<Vec<_>>(), vec![AlertKind::DaysBefore { days: 0 }]);
        // 이미 띄운 건 다시 안 띄운다
        let sent = a[0].key.clone();
        assert!(pending(std::slice::from_ref(&t), at("2026-12-20 15:01"), &s, |k| k == sent).is_empty());
        // 다음 날부터는 지남 알림 (하루 한 번)
        let a = pending(std::slice::from_ref(&t), at("2026-12-22 10:00"), &s, none);
        assert_eq!(a.iter().map(|x| x.kind).collect::<Vec<_>>(), vec![AlertKind::Overdue { days: 2 }]);
        assert_eq!(message(&a[0], "en").0, "VaultTasks · Overdue by 2 days");
    }

    #[test]
    fn timed_schedule() {
        let t = task("- [ ] 회의 ⏰ 14:00 📅 2026-12-20");
        let s = ReminderSettings::default();
        let none = |_: &str| false;
        let kinds = |now: &str| pending(std::slice::from_ref(&t), at(now), &s, none).iter().map(|x| x.kind).collect::<Vec<_>>();
        assert_eq!(kinds("2026-12-20 13:29"), vec![]);
        assert_eq!(kinds("2026-12-20 13:30"), vec![AlertKind::MinutesBefore { minutes: 30 }]);
        // 마감 시각에는 '지금 마감' 하나만 (30분 전 알림은 마감이 지나 띄우지 않는다)
        assert_eq!(kinds("2026-12-20 14:00"), vec![AlertKind::MinutesBefore { minutes: 0 }]);
        // 당일 9시 알림은 시각 있는 할 일에는 없다
        assert!(!kinds("2026-12-20 10:00").contains(&AlertKind::DaysBefore { days: 0 }));
        assert_eq!(message(&pending(std::slice::from_ref(&t), at("2026-12-20 13:30"), &s, none)[0], "ko").1, "회의\n12/20 14:00");
    }

    #[test]
    fn done_and_disabled_and_window() {
        let s = ReminderSettings::default();
        let none = |_: &str| false;
        assert!(pending(&[task("- [x] 끝 📅 2026-12-20")], at("2026-12-20 10:00"), &s, none).is_empty());
        let off = ReminderSettings { enabled: false, ..s.clone() };
        assert!(pending(&[task("- [ ] a 📅 2026-12-20")], at("2026-12-20 10:00"), &off, none).is_empty());
        // 12시간이 지나 버린 알림은 버린다
        assert!(pending(&[task("- [ ] a 📅 2026-12-20")], at("2026-12-20 21:01"), &s, none).is_empty());
    }

    #[test]
    fn summary_and_plain() {
        assert_eq!(plain("[[Projects/Alpha#Plan|알파]] 와 [[Projects/Beta]] **급함** [문서](https://x)"), "알파 와 Beta 급함 문서");
        let t = task("- [ ] a 📅 2026-12-20");
        let a = pending(std::slice::from_ref(&t), at("2026-12-20 09:00"), &ReminderSettings::default(), |_| false);
        let many: Vec<Alert> = std::iter::repeat_n(a[0].clone(), 5).collect();
        assert_eq!(summary(&many, "ko"), ("VaultTasks · 마감 알림 5개".to_string(), "• a\n• a\n• a\n외 2개".to_string()));
    }

    #[test]
    fn sanitize_settings() {
        let mut s = ReminderSettings { days_before: vec![0, 1, 1, 99], at_time: "25:00".into(), catch_up_hours: 0, ..Default::default() };
        s.sanitize();
        assert_eq!(s.days_before, vec![1, 0]);
        assert_eq!(s.at_time, "09:00");
        assert_eq!(s.catch_up_hours, 1);
    }
}
