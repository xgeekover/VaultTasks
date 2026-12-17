//! 마크다운에서 할 일 줄을 찾고 필드를 읽는다.
//!
//! 지원하는 표기:
//! - Obsidian Tasks 플러그인 이모지: 📅 마감(📆 🗓 도 인정), ⏳ 예정, 🛫 시작, ➕ 생성, ✅ 완료, ❌ 취소,
//!   🔺⏫🔼🔽⏬ 우선순위, 🔁 반복, 🆔 ⛔ 🏁 (읽고 화면에서는 숨김)
//! - Dataview 인라인 필드: `[due:: 2026-12-20]`, `(due:: 2026-12-20T14:30)`, scheduled, start, created,
//!   completion, cancelled, priority, repeat, time
//! - 마감 시각(이 앱 확장): `⏰ 14:30`. Tasks 플러그인이 마감 날짜를 계속 알아보도록 설명 쪽(필드 앞)에 둔다.
//!
//! 코드 블록(``` / ~~~)과 문서 앞 YAML 머리말 안의 줄은 할 일로 보지 않는다.

use std::ops::Range;
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveTime};
use regex::Regex;

use crate::model::{FieldStyle, Priority, TaskState};
use crate::util::{parse_date, parse_date_time, parse_hm};

pub(crate) static TASK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^((?:[ \t]*>)*)([ \t]*)([-*+]|\d{1,9}[.)])[ \t]+\[([^\]])\](?:[ \t]+(.*?))?[ \t]*$").unwrap()
});
pub(crate) static DATE_FIELD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(📅|📆|🗓|⏳|⌛|🛫|➕|✅|❌)\x{FE0F}?[ \t]*(\d{4}-\d{2}-\d{2})").unwrap()
});
pub(crate) static PRIORITY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(🔺|⏫|🔼|🔽|⏬)\x{FE0F}?").unwrap());
pub(crate) static TIME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"⏰\x{FE0F}?[ \t]*(\d{1,2}:\d{2})").unwrap());
static MISC_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"🆔\x{FE0F}?[ \t]*[A-Za-z0-9_-]+|⛔\x{FE0F}?[ \t]*[A-Za-z0-9_,-]+|🏁\x{FE0F}?[ \t]*[A-Za-z]+").unwrap()
});
pub(crate) static RECUR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"🔁\x{FE0F}?[ \t]*([^📅📆🗓⏳⌛🛫➕✅❌🔺⏫🔼🔽⏬🆔⛔🏁⏰\[\(#^]*)").unwrap()
});
pub(crate) static DATAVIEW_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\[\(]([A-Za-z]+)::[ \t]*([^\]\)]*)[\]\)]").unwrap());
pub(crate) static BLOCK_ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]\^([A-Za-z0-9-]+)[ \t]*$").unwrap());
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[\s(])#([\p{L}\p{N}_/-]*[\p{L}_/-][\p{L}\p{N}_/-]*)").unwrap()
});
static HEADING_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})[ \t]+(.+?)[ \t]*$").unwrap());
static SPACES_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]{2,}").unwrap());

/// Dataview 키 중 이 앱이 아는 것
pub(crate) const DV_KEYS: [&str; 9] =
    ["due", "scheduled", "start", "created", "completion", "cancelled", "priority", "repeat", "time"];

/// 할 일 줄의 위치 정보
#[derive(Debug, Clone, PartialEq)]
pub struct LineParts {
    pub status: char,
    /// 체크박스 안 글자의 바이트 범위
    pub status_range: Range<usize>,
    /// 설명이 시작하는 바이트 위치 (설명이 없으면 줄 끝)
    pub body_start: usize,
    pub depth: usize,
}

/// 한 줄이 할 일이면 위치 정보를 돌려준다. `line` 에는 줄바꿈 문자가 없어야 한다.
pub fn split_task_line(line: &str) -> Option<LineParts> {
    let c = TASK_RE.captures(line)?;
    let st = c.get(4)?;
    let status = st.as_str().chars().next()?;
    let indent = c.get(2).map_or("", |m| m.as_str());
    let cols: usize = indent.chars().map(|ch| if ch == '\t' { 4 } else { 1 }).sum();
    let depth = if indent.contains('\t') { cols / 4 } else { cols / 2 }.min(8);
    let body_start = c.get(5).map_or(line.len(), |m| m.start());
    Some(LineParts { status, status_range: st.range(), body_start, depth })
}

/// 설명 부분에서 읽은 필드
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fields {
    pub text: String,
    pub tags: Vec<String>,
    pub due: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    pub scheduled: Option<NaiveDate>,
    pub start: Option<NaiveDate>,
    pub created: Option<NaiveDate>,
    pub done: Option<NaiveDate>,
    pub cancelled: Option<NaiveDate>,
    pub priority: Priority,
    pub recurrence: Option<String>,
    pub style: FieldStyle,
    /// 어떤 필드든 하나라도 있었는지
    pub has_fields: bool,
}

/// 필드가 차지하는 바이트 범위들 (겹치지 않게 정렬·병합)
pub(crate) fn field_ranges(body: &str) -> Vec<Range<usize>> {
    let mut r: Vec<Range<usize>> = Vec::new();
    r.extend(DATE_FIELD_RE.find_iter(body).map(|m| m.range()));
    r.extend(PRIORITY_RE.find_iter(body).map(|m| m.range()));
    r.extend(TIME_RE.find_iter(body).map(|m| m.range()));
    r.extend(MISC_RE.find_iter(body).map(|m| m.range()));
    r.extend(RECUR_RE.find_iter(body).map(|m| m.range()));
    for c in DATAVIEW_RE.captures_iter(body) {
        if DV_KEYS.contains(&c[1].to_ascii_lowercase().as_str()) {
            r.push(c.get(0).unwrap().range());
        }
    }
    if let Some(m) = BLOCK_ID_RE.find(body) {
        r.push(m.range());
    }
    merge(r)
}

fn merge(mut r: Vec<Range<usize>>) -> Vec<Range<usize>> {
    r.sort_by_key(|x| x.start);
    let mut out: Vec<Range<usize>> = Vec::with_capacity(r.len());
    for x in r {
        match out.last_mut() {
            Some(last) if x.start <= last.end => last.end = last.end.max(x.end),
            _ => out.push(x),
        }
    }
    out
}

/// 설명 부분에서 필드를 읽고, 필드를 뺀 설명을 만든다.
pub fn parse_fields(body: &str, global_filter: Option<&str>) -> Fields {
    let mut f = Fields::default();
    let mut emoji_used = false;
    let mut dv_used = false;
    let mut due_from_dv = false;

    for c in DATE_FIELD_RE.captures_iter(body) {
        let Some(d) = parse_date(&c[2]) else { continue };
        emoji_used = true;
        let slot = match &c[1] {
            "📅" | "📆" | "🗓" => &mut f.due,
            "⏳" | "⌛" => &mut f.scheduled,
            "🛫" => &mut f.start,
            "➕" => &mut f.created,
            "✅" => &mut f.done,
            _ => &mut f.cancelled,
        };
        slot.get_or_insert(d);
    }
    if let Some(c) = PRIORITY_RE.captures(body)
        && let Some(p) = Priority::from_emoji(&c[1]) {
            f.priority = p;
            emoji_used = true;
        }
    if let Some(c) = TIME_RE.captures(body) {
        f.due_time = parse_hm(&c[1]);
    }
    if let Some(c) = RECUR_RE.captures(body) {
        let rule = c[1].trim();
        if !rule.is_empty() {
            f.recurrence = Some(rule.to_string());
            emoji_used = true;
        }
    }
    for c in DATAVIEW_RE.captures_iter(body) {
        let key = c[1].to_ascii_lowercase();
        let val = c[2].trim();
        match key.as_str() {
            "due" => {
                if let Some((d, t)) = parse_date_time(val) {
                    if f.due.is_none() {
                        f.due = Some(d);
                        due_from_dv = true;
                    }
                    if t.is_some() && f.due_time.is_none() {
                        f.due_time = t;
                    }
                    dv_used = true;
                }
            }
            "time" => {
                if f.due_time.is_none() {
                    f.due_time = parse_hm(val);
                }
                dv_used = true;
            }
            "scheduled" | "start" | "created" | "completion" | "cancelled" => {
                if let Some((d, _)) = parse_date_time(val) {
                    let slot = match key.as_str() {
                        "scheduled" => &mut f.scheduled,
                        "start" => &mut f.start,
                        "created" => &mut f.created,
                        "completion" => &mut f.done,
                        _ => &mut f.cancelled,
                    };
                    slot.get_or_insert(d);
                    dv_used = true;
                }
            }
            "priority" => {
                if let Some(p) = Priority::from_word(val) {
                    if f.priority == Priority::Normal {
                        f.priority = p;
                    }
                    dv_used = true;
                }
            }
            "repeat" => {
                if !val.is_empty() && f.recurrence.is_none() {
                    f.recurrence = Some(val.to_string());
                }
                dv_used = true;
            }
            _ => {}
        }
    }
    f.style = if due_from_dv || (dv_used && !emoji_used) { FieldStyle::Dataview } else { FieldStyle::Emoji };
    f.has_fields = emoji_used || dv_used || f.due_time.is_some();

    // 필드를 뺀 설명
    let mut text = String::with_capacity(body.len());
    let mut pos = 0;
    for r in field_ranges(body) {
        text.push_str(&body[pos..r.start]);
        text.push(' ');
        pos = r.end;
    }
    text.push_str(&body[pos..]);
    if let Some(g) = global_filter {
        text = remove_token(&text, g);
    }
    let text = SPACES_RE.replace_all(text.trim(), " ").into_owned();

    let mut tags: Vec<String> = Vec::new();
    for c in TAG_RE.captures_iter(&text) {
        let t = format!("#{}", &c[1]);
        if !tags.contains(&t) {
            tags.push(t);
        }
    }
    f.tags = tags;
    f.text = text;
    f
}

/// 공백으로 구분된 낱말 `token` 을 지운다.
fn remove_token(text: &str, token: &str) -> String {
    text.split(' ').filter(|w| *w != token).collect::<Vec<_>>().join(" ")
}

/// 전역 필터: 설정하면 이 낱말이 들어 있는 할 일만 모은다 (Tasks 플러그인의 Global filter 와 같은 뜻).
pub fn passes_global_filter(body: &str, global_filter: Option<&str>) -> bool {
    match global_filter {
        Some(g) => body.split_whitespace().any(|w| w == g),
        None => true,
    }
}

/// 문서에서 찾은 할 일 하나 (위치와 필드)
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTask {
    pub line: usize,
    pub raw: String,
    pub status: char,
    pub state: TaskState,
    pub depth: usize,
    pub heading: Option<String>,
    pub fields: Fields,
}

/// 줄 하나를 비교·처리할 형태로: 끝의 `\r` 과 (첫 줄이면) BOM 을 뗀다.
pub fn clean_line(line: &str, index: usize) -> &str {
    let l = line.strip_suffix('\r').unwrap_or(line);
    if index == 0 { l.strip_prefix('\u{FEFF}').unwrap_or(l) } else { l }
}

/// 문서 전체에서 할 일을 찾는다.
pub fn parse_document(content: &str, global_filter: Option<&str>) -> Vec<ParsedTask> {
    let global_filter = global_filter.map(str::trim).filter(|g| !g.is_empty());
    let mut out = Vec::new();
    let mut heading: Option<String> = None;
    let mut fence: Option<(char, usize)> = None;
    let mut in_front_matter = false;

    for (i, line) in content.split('\n').enumerate() {
        let line = clean_line(line, i);
        if i == 0 && line.trim_end() == "---" {
            in_front_matter = true;
            continue;
        }
        if in_front_matter {
            if matches!(line.trim_end(), "---" | "...") {
                in_front_matter = false;
            }
            continue;
        }
        let trimmed = line.trim_start();
        if let Some((ch, n)) = fence {
            let run = trimmed.chars().take_while(|c| *c == ch).count();
            if run >= n && trimmed[run * ch.len_utf8()..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(ch) = trimmed.chars().next().filter(|c| *c == '`' || *c == '~') {
            let run = trimmed.chars().take_while(|c| *c == ch).count();
            if run >= 3 {
                fence = Some((ch, run));
                continue;
            }
        }
        if let Some(c) = HEADING_RE.captures(line) {
            heading = Some(c[2].trim_end_matches('#').trim().to_string());
            continue;
        }
        let Some(parts) = split_task_line(line) else { continue };
        let body = &line[parts.body_start..];
        if !passes_global_filter(body, global_filter) {
            continue;
        }
        let fields = parse_fields(body, global_filter);
        if fields.text.is_empty() && !fields.has_fields {
            continue;
        }
        out.push(ParsedTask {
            line: i,
            raw: line.to_string(),
            status: parts.status,
            state: TaskState::from_status(parts.status),
            depth: parts.depth,
            heading: heading.clone(),
            fields,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Option<NaiveDate> {
        parse_date(s)
    }

    #[test]
    fn tasks_emoji_format() {
        let f = parse_fields("보고서 제출 #업무 ⏫ 🔁 every week 🛫 2026-12-01 ⏳ 2026-12-18 📅 2026-12-20 ^abc-1", None);
        assert_eq!(f.text, "보고서 제출 #업무");
        assert_eq!(f.tags, vec!["#업무"]);
        assert_eq!(f.priority, Priority::High);
        assert_eq!(f.recurrence.as_deref(), Some("every week"));
        assert_eq!(f.start, d("2026-12-01"));
        assert_eq!(f.scheduled, d("2026-12-18"));
        assert_eq!(f.due, d("2026-12-20"));
        assert_eq!(f.style, FieldStyle::Emoji);
    }

    #[test]
    fn alternative_due_emojis_and_variation_selector() {
        assert_eq!(parse_fields("a 📆 2026-01-02", None).due, d("2026-01-02"));
        assert_eq!(parse_fields("a 🗓️ 2026-01-03", None).due, d("2026-01-03"));
        assert_eq!(parse_fields("a 🗓️ 2026-01-03", None).text, "a");
        assert_eq!(parse_fields("a 🔼️", None).priority, Priority::Medium);
    }

    #[test]
    fn due_time_marker() {
        let f = parse_fields("회의 준비 ⏰ 9:30 📅 2026-12-20", None);
        assert_eq!(f.text, "회의 준비");
        assert_eq!(f.due_time, NaiveTime::from_hms_opt(9, 30, 0));
    }

    #[test]
    fn dataview_format() {
        let f = parse_fields("Write spec [due:: 2026-12-20T14:30] [priority:: high] (repeat:: every day) [project:: X]", None);
        assert_eq!(f.due, d("2026-12-20"));
        assert_eq!(f.due_time, NaiveTime::from_hms_opt(14, 30, 0));
        assert_eq!(f.priority, Priority::High);
        assert_eq!(f.recurrence.as_deref(), Some("every day"));
        assert_eq!(f.style, FieldStyle::Dataview);
        // 모르는 Dataview 필드는 설명에 남긴다
        assert_eq!(f.text, "Write spec [project:: X]");
    }

    #[test]
    fn done_dates() {
        let f = parse_fields("x ✅ 2026-12-17", None);
        assert_eq!(f.done, d("2026-12-17"));
        let f = parse_fields("x [completion:: 2026-12-17]", None);
        assert_eq!(f.done, d("2026-12-17"));
    }

    #[test]
    fn task_line_shapes() {
        for (line, status, depth) in [
            ("- [ ] a", ' ', 0),
            ("* [x] a", 'x', 0),
            ("+ [/] a", '/', 0),
            ("1. [-] a", '-', 0),
            ("2) [>] a", '>', 0),
            ("\t- [ ] a", ' ', 1),
            ("    - [ ] a", ' ', 2),
            ("> - [ ] in callout", ' ', 0),
            ("> > * [ ] nested quote", ' ', 0),
        ] {
            let p = split_task_line(line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(p.status, status, "{line}");
            assert_eq!(p.depth, depth, "{line}");
        }
        for line in ["- [ ]a", "-[ ] a", "- [] a", "[ ] a", "- [  ] a", "text - [ ] a"] {
            assert!(split_task_line(line).is_none(), "{line}");
        }
    }

    #[test]
    fn document_skips_code_and_front_matter() {
        let doc = "---\ntitle: x\n- [ ] not a task\n---\n# 업무\n- [ ] one 📅 2026-12-20\n```\n- [ ] in code\n```\n~~~~md\n- [ ] in tilde\n~~~~\n## 집\n  - [x] two\n- [ ]   \n- [ ] 📅 2026-12-21\n";
        let t = parse_document(doc, None);
        let texts: Vec<_> = t.iter().map(|x| (x.line, x.fields.text.as_str(), x.heading.as_deref())).collect();
        assert_eq!(texts, vec![(5, "one", Some("업무")), (13, "two", Some("집")), (15, "", Some("집"))]);
        assert_eq!(t[1].state, TaskState::Done);
    }

    #[test]
    fn crlf_and_bom() {
        let doc = "\u{FEFF}- [ ] first\r\n- [ ] second\r\n";
        let t = parse_document(doc, None);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].raw, "- [ ] first");
        assert_eq!(t[1].raw, "- [ ] second");
    }

    #[test]
    fn global_filter() {
        let doc = "- [ ] #task 포함 📅 2026-12-20\n- [ ] 빠짐\n- [ ] #taskforce 다른 태그\n";
        let t = parse_document(doc, Some("#task"));
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].fields.text, "포함");
        assert!(t[0].fields.tags.is_empty());
    }

    #[test]
    fn tags_are_not_numbers_or_headings() {
        let f = parse_fields("이슈 #123 해결 #버그/긴급 (#괄호)", None);
        assert_eq!(f.tags, vec!["#버그/긴급", "#괄호"]);
    }
}
