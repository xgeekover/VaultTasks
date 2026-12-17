//! 볼트 파일에 쓰기: 완료 표시, 마감 바꾸기, 새 할 일 추가.
//!
//! 안전 규칙
//! - 쓰기 전에 파일을 다시 읽어, 화면에 보이던 줄이 그대로 있는지 확인한다. 줄이 옮겨졌으면
//!   같은 내용의 줄이 딱 하나일 때만 그 줄을 고친다. 아니면 고치지 않고 `Conflict` 를 돌려준다.
//! - 고치는 줄 말고는 한 글자도 바꾸지 않는다 (줄바꿈 CRLF/LF, BOM, 마지막 줄바꿈 유무 그대로).
//! - 같은 폴더의 임시 파일에 다 쓴 뒤 이름을 바꿔, 도중에 꺼져도 반쯤 쓴 파일이 남지 않는다.

use std::fmt;
use std::io;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

use crate::model::{FieldStyle, Priority};
use crate::parse::{
    BLOCK_ID_RE, DATAVIEW_RE, DATE_FIELD_RE, TIME_RE, clean_line, field_ranges, parse_fields, split_task_line,
};
use crate::recur::{advance, parse_rule};

#[derive(Debug)]
pub enum EditError {
    Io(io::Error),
    /// 파일이 그새 바뀌어 고칠 줄을 확실히 찾지 못함
    Conflict,
    NotATask,
    Invalid(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "파일 읽기/쓰기 실패: {e}"),
            Self::Conflict => write!(f, "파일이 바뀌어 이 할 일을 찾지 못했습니다. 새로고침 후 다시 시도하세요."),
            Self::NotATask => write!(f, "이 줄은 할 일이 아닙니다."),
            Self::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<io::Error> for EditError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

pub type EditResult<T> = Result<T, EditError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteOptions {
    /// 완료하면 `✅ 날짜` (Dataview 는 `[completion:: 날짜]`) 를 붙인다
    pub stamp_done: bool,
    /// 필드가 하나도 없는 할 일에 새 필드를 넣을 때 쓸 표기
    pub default_style: FieldStyle,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self { stamp_done: true, default_style: FieldStyle::Emoji }
    }
}

/// 반복 할 일을 완료했을 때 어떻게 됐는지
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecurrenceOutcome {
    /// 반복이 아님
    None,
    /// 다음 할 일을 바로 위 줄에 만들었음
    Created,
    /// 규칙을 알아보지 못해 다음 할 일을 만들지 않았음
    Unsupported,
}

// ─────────────────────────── 줄 단위 (순수 함수) ───────────────────────────

/// (체크박스까지의 앞부분, 설명) 으로 나눈다.
fn split(line: &str) -> EditResult<(String, String, Range<usize>)> {
    let p = split_task_line(line).ok_or(EditError::NotATask)?;
    Ok((line[..p.body_start].to_string(), line[p.body_start..].to_string(), p.status_range))
}

fn join(prefix: &str, body: &str) -> String {
    let body = body.trim_end();
    if body.is_empty() {
        prefix.trim_end().to_string()
    } else if prefix.ends_with([' ', '\t']) {
        format!("{prefix}{body}")
    } else {
        format!("{prefix} {body}")
    }
}

/// 블록 id(`^abc`) 앞에 필드를 붙인다.
fn append_field(body: &str, field: &str) -> String {
    let (main, bid) = match BLOCK_ID_RE.find(body) {
        Some(m) => (&body[..m.start()], &body[m.start()..]),
        None => (body, ""),
    };
    let main = main.trim_end();
    if main.is_empty() { format!("{field}{bid}") } else { format!("{main} {field}{bid}") }
}

/// 여러 범위를 지우거나 바꾼다. 지울 때는 앞의 공백 하나도 같이 지운다.
fn apply_edits(body: &str, mut edits: Vec<(Range<usize>, Option<String>)>) -> String {
    edits.sort_by_key(|(r, _)| std::cmp::Reverse(r.start));
    let mut s = body.to_string();
    let mut last_start = usize::MAX;
    for (mut r, rep) in edits {
        if r.end > last_start {
            continue; // 겹치는 편집은 건너뛴다
        }
        match rep {
            Some(text) => s.replace_range(r.clone(), &text),
            None => {
                if r.start > 0 && matches!(s.as_bytes()[r.start - 1], b' ' | b'\t') {
                    r.start -= 1;
                }
                s.replace_range(r.clone(), "");
            }
        }
        last_start = r.start;
    }
    s
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Due,
    Scheduled,
    Start,
    Created,
    Done,
    Cancelled,
}

/// 날짜 필드마다 (종류, 날짜 값의 범위, 필드 전체 범위, 값 원문)
fn date_fields(body: &str) -> Vec<(Kind, Range<usize>, Range<usize>, String)> {
    let mut out = Vec::new();
    for c in DATE_FIELD_RE.captures_iter(body) {
        let kind = match &c[1] {
            "📅" | "📆" | "🗓" => Kind::Due,
            "⏳" | "⌛" => Kind::Scheduled,
            "🛫" => Kind::Start,
            "➕" => Kind::Created,
            "✅" => Kind::Done,
            _ => Kind::Cancelled,
        };
        let v = c.get(2).unwrap();
        out.push((kind, v.range(), c.get(0).unwrap().range(), v.as_str().to_string()));
    }
    for c in DATAVIEW_RE.captures_iter(body) {
        let kind = match c[1].to_ascii_lowercase().as_str() {
            "due" => Kind::Due,
            "scheduled" => Kind::Scheduled,
            "start" => Kind::Start,
            "created" => Kind::Created,
            "completion" => Kind::Done,
            "cancelled" => Kind::Cancelled,
            _ => continue,
        };
        let v = c.get(2).unwrap();
        out.push((kind, v.range(), c.get(0).unwrap().range(), v.as_str().to_string()));
    }
    out
}

fn time_fields(body: &str) -> Vec<Range<usize>> {
    let mut r: Vec<Range<usize>> = TIME_RE.find_iter(body).map(|m| m.range()).collect();
    for c in DATAVIEW_RE.captures_iter(body) {
        if c[1].eq_ignore_ascii_case("time") {
            r.push(c.get(0).unwrap().range());
        }
    }
    r
}

/// 완료 / 완료 취소. 완료 취소는 상태를 `[ ]` 로 되돌리고 완료 날짜 필드를 지운다.
pub fn set_done_line(line: &str, done: bool, today: NaiveDate, opts: WriteOptions) -> EditResult<String> {
    let (prefix, body, st) = split(line)?;
    let fields = parse_fields(&body, None);
    let style = if fields.has_fields { fields.style } else { opts.default_style };
    let new_status = if done { "x" } else { " " };
    let prefix = format!("{}{}{}", &prefix[..st.start], new_status, &prefix[st.end..]);
    let body = if done {
        if opts.stamp_done && fields.done.is_none() {
            let stamp = match style {
                FieldStyle::Emoji => format!("✅ {today}"),
                FieldStyle::Dataview => format!("[completion:: {today}]"),
            };
            append_field(&body, &stamp)
        } else {
            body
        }
    } else {
        let edits = date_fields(&body)
            .into_iter()
            .filter(|(k, ..)| *k == Kind::Done)
            .map(|(_, _, whole, _)| (whole, None))
            .collect();
        apply_edits(&body, edits)
    };
    Ok(join(&prefix, &body))
}

/// 반복 할 일의 다음 할 일 줄. 반복이 아니면 `Ok(None)`, 규칙을 모르면 `Err(())`.
pub fn next_recurrence_line(line: &str, today: NaiveDate) -> EditResult<Result<Option<String>, ()>> {
    let (prefix, body, st) = split(line)?;
    let f = parse_fields(&body, None);
    let Some(rule_text) = f.recurrence.as_deref() else { return Ok(Ok(None)) };
    let Some(rule) = parse_rule(rule_text) else { return Ok(Err(())) };
    let Some(reference) = f.due.or(f.scheduled).or(f.start) else { return Ok(Err(())) };
    let base = if rule.when_done { today } else { reference };
    let Some(next) = advance(base, rule) else { return Ok(Err(())) };
    let delta = next - reference;

    let mut edits: Vec<(Range<usize>, Option<String>)> = Vec::new();
    for (kind, value, whole, text) in date_fields(&body) {
        match kind {
            Kind::Due | Kind::Scheduled | Kind::Start => {
                let Some(d) = crate::util::parse_date(text.get(..10).unwrap_or("")) else { continue };
                let shifted = d + delta;
                let new_text = format!("{shifted}{}", text.get(10..).unwrap_or(""));
                edits.push((value, Some(new_text)));
            }
            Kind::Created => {
                edits.push((value, Some(today.to_string())));
            }
            Kind::Done | Kind::Cancelled => edits.push((whole, None)),
        }
    }
    if let Some(m) = BLOCK_ID_RE.find(&body) {
        edits.push((m.range(), None));
    }
    let body = apply_edits(&body, edits);
    let prefix = format!("{} {}", &prefix[..st.start], &prefix[st.end..]);
    Ok(Ok(Some(join(&prefix, &body))))
}

/// 필드 영역(이모지·Dataview 필드)이 시작하는 위치. 없으면 블록 id 앞.
fn field_region_start(body: &str) -> usize {
    field_ranges(body).first().map(|r| r.start).unwrap_or_else(|| BLOCK_ID_RE.find(body).map_or(body.len(), |m| m.start()))
}

fn insert_time(body: &str, t: NaiveTime) -> String {
    let pos = field_region_start(body);
    let head = body[..pos].trim_end();
    let tail = body[pos..].trim_start();
    let token = format!("⏰ {}", t.format("%H:%M"));
    match (head.is_empty(), tail.is_empty()) {
        (true, true) => token,
        (true, false) => format!("{token} {tail}"),
        (false, true) => format!("{head} {token}"),
        (false, false) => format!("{head} {token} {tail}"),
    }
}

/// 마감 날짜·시각을 바꾸거나(`Some`) 지운다(`None`).
pub fn set_due_line(line: &str, due: Option<(NaiveDate, Option<NaiveTime>)>, opts: WriteOptions) -> EditResult<String> {
    let (prefix, body, _) = split(line)?;
    let fields = parse_fields(&body, None);
    let dfs = date_fields(&body);
    let dues: Vec<_> = dfs.iter().filter(|(k, ..)| *k == Kind::Due).collect();
    let times = time_fields(&body);

    let Some((date, time)) = due else {
        let mut edits: Vec<(Range<usize>, Option<String>)> = dues.iter().map(|(_, _, w, _)| (w.clone(), None)).collect();
        edits.extend(times.into_iter().map(|r| (r, None)));
        return Ok(join(&prefix, &apply_edits(&body, edits)));
    };

    let body = if let Some((_, value, whole, _)) = dues.first() {
        let is_dataview = body[whole.clone()].starts_with(['[', '(']);
        let mut edits: Vec<(Range<usize>, Option<String>)> = Vec::new();
        // 첫 마감만 남기고 나머지 마감 필드는 지운다
        for (_, _, w, _) in dues.iter().skip(1) {
            edits.push((w.clone(), None));
        }
        if is_dataview {
            let v = match time {
                Some(t) => format!("{date}T{}", t.format("%H:%M")),
                None => date.to_string(),
            };
            edits.push((value.clone(), Some(v)));
            edits.extend(times.iter().cloned().map(|r| (r, None)));
            apply_edits(&body, edits)
        } else {
            edits.push((value.clone(), Some(date.to_string())));
            match time {
                Some(t) if !times.is_empty() => {
                    edits.push((times[0].clone(), Some(format!("⏰ {}", t.format("%H:%M")))));
                    edits.extend(times.iter().skip(1).cloned().map(|r| (r, None)));
                    apply_edits(&body, edits)
                }
                Some(t) => insert_time(&apply_edits(&body, edits), t),
                None => {
                    edits.extend(times.iter().cloned().map(|r| (r, None)));
                    apply_edits(&body, edits)
                }
            }
        }
    } else {
        let style = if fields.has_fields { fields.style } else { opts.default_style };
        let cleared = apply_edits(&body, times.iter().cloned().map(|r| (r, None)).collect());
        match style {
            FieldStyle::Emoji => {
                let b = append_field(&cleared, &format!("📅 {date}"));
                match time {
                    Some(t) => insert_time(&b, t),
                    None => b,
                }
            }
            FieldStyle::Dataview => {
                let v = match time {
                    Some(t) => format!("{date}T{}", t.format("%H:%M")),
                    None => date.to_string(),
                };
                append_field(&cleared, &format!("[due:: {v}]"))
            }
        }
    };
    Ok(join(&prefix, &body))
}

/// 설명 글을 바꾼다. 날짜·우선순위 같은 필드와 블록 id 는 원래 순서대로 글 뒤에 남긴다.
/// 원래 줄에 전역 필터 낱말이 있었으면 새 글 앞에 다시 붙인다.
pub fn set_text_line(line: &str, new_text: &str, global_filter: Option<&str>) -> EditResult<String> {
    let (prefix, body, _) = split(line)?;
    let text: String = new_text.replace(['\r', '\n', '\t'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(EditError::Invalid("할 일 내용이 비어 있습니다.".into()));
    }
    let gf = global_filter.map(str::trim).filter(|g| !g.is_empty());
    let mut out = String::new();
    if let Some(g) = gf
        && crate::parse::passes_global_filter(&body, Some(g))
        && !text.split_whitespace().any(|w| w == g)
    {
        out.push_str(g);
        out.push(' ');
    }
    out.push_str(&text);
    for r in field_ranges(&body) {
        let f = body[r].trim();
        if !f.is_empty() {
            out.push(' ');
            out.push_str(f);
        }
    }
    Ok(join(&prefix, &out))
}

/// 우선순위를 바꾼다. 보통(`Normal`)이면 우선순위 필드를 지운다.
/// 이모지는 `⏰` 시각 뒤, 날짜 필드 앞에 넣는다 (새 할 일을 만들 때와 같은 자리).
pub fn set_priority_line(line: &str, priority: Priority, opts: WriteOptions) -> EditResult<String> {
    let (prefix, body, _) = split(line)?;
    let fields = parse_fields(&body, None);
    let style = if fields.has_fields { fields.style } else { opts.default_style };
    let mut edits: Vec<(Range<usize>, Option<String>)> =
        crate::parse::PRIORITY_RE.find_iter(&body).map(|m| (m.range(), None)).collect();
    for c in DATAVIEW_RE.captures_iter(&body) {
        if c[1].eq_ignore_ascii_case("priority") {
            edits.push((c.get(0).unwrap().range(), None));
        }
    }
    let cleared = apply_edits(&body, edits);
    let body = match (style, priority) {
        (_, Priority::Normal) => cleared,
        (FieldStyle::Dataview, p) => append_field(&cleared, &format!("[priority:: {}]", p.word())),
        (FieldStyle::Emoji, p) => {
            let token = p.emoji().unwrap_or_default();
            let times = time_fields(&cleared);
            // 시각 필드가 아닌 첫 필드(블록 id 포함) 앞. 없으면 끝.
            let pos = field_ranges(&cleared)
                .into_iter()
                .find(|r| !times.iter().any(|t| t.start <= r.start && r.end <= t.end))
                .map_or(cleared.len(), |r| r.start);
            let head = cleared[..pos].trim_end();
            let tail = cleared[pos..].trim_start();
            match (head.is_empty(), tail.is_empty()) {
                (true, true) => token.to_string(),
                (true, false) => format!("{token} {tail}"),
                (false, true) => format!("{head} {token}"),
                (false, false) => format!("{head} {token} {tail}"),
            }
        }
    };
    Ok(join(&prefix, &body))
}

/// 새 할 일의 내용
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewTask {
    pub text: String,
    pub due: Option<NaiveDate>,
    #[serde(with = "crate::model::hm_opt")]
    pub due_time: Option<NaiveTime>,
    pub priority: Priority,
    /// 생성 날짜를 붙일 때 (Tasks: `➕`)
    pub created: Option<NaiveDate>,
}

/// 새 할 일 줄을 만든다. 필드 순서는 Tasks 플러그인 기본 순서(우선순위, 생성, 마감)를 따른다.
pub fn build_task_line(t: &NewTask, style: FieldStyle, global_filter: Option<&str>) -> EditResult<String> {
    let text: String = t.text.replace(['\r', '\n', '\t'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(EditError::Invalid("할 일 내용이 비어 있습니다.".into()));
    }
    let mut s = String::from("- [ ] ");
    if let Some(g) = global_filter.map(str::trim).filter(|g| !g.is_empty()) {
        s.push_str(g);
        s.push(' ');
    }
    s.push_str(&text);
    match style {
        FieldStyle::Emoji => {
            if let (Some(_), Some(tm)) = (t.due, t.due_time) {
                s.push_str(&format!(" ⏰ {}", tm.format("%H:%M")));
            }
            if let Some(e) = t.priority.emoji() {
                s.push(' ');
                s.push_str(e);
            }
            if let Some(c) = t.created {
                s.push_str(&format!(" ➕ {c}"));
            }
            if let Some(d) = t.due {
                s.push_str(&format!(" 📅 {d}"));
            }
        }
        FieldStyle::Dataview => {
            if t.priority != Priority::Normal {
                s.push_str(&format!(" [priority:: {}]", t.priority.word()));
            }
            if let Some(c) = t.created {
                s.push_str(&format!(" [created:: {c}]"));
            }
            if let Some(d) = t.due {
                match t.due_time {
                    Some(tm) => s.push_str(&format!(" [due:: {d}T{}]", tm.format("%H:%M"))),
                    None => s.push_str(&format!(" [due:: {d}]")),
                }
            }
        }
    }
    Ok(s)
}

// ─────────────────────────── 파일 단위 ───────────────────────────

fn read_lines(path: &Path) -> io::Result<Vec<String>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "UTF-8 이 아닌 파일은 고치지 않습니다"))?;
    Ok(text.split('\n').map(str::to_string).collect())
}

/// 같은 폴더의 임시 파일에 쓴 뒤 이름을 바꾼다.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("상위 폴더 없음"))?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{name}.vaulttasks-tmp"));
    if let Err(e) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn locate(lines: &[String], line: usize, raw: &str) -> EditResult<usize> {
    if lines.get(line).map(|l| clean_line(l, line)) == Some(raw) {
        return Ok(line);
    }
    let hits: Vec<usize> = lines.iter().enumerate().filter(|(i, l)| clean_line(l, *i) == raw).map(|(i, _)| i).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(EditError::Conflict),
    }
}

/// 원래 줄의 `\r` 과 BOM 을 지키면서 바꾼다.
fn rewrap(original: &str, index: usize, new_clean: &str) -> String {
    let cr = if original.ends_with('\r') { "\r" } else { "" };
    let bom = if index == 0 && original.starts_with('\u{FEFF}') { "\u{FEFF}" } else { "" };
    format!("{bom}{new_clean}{cr}")
}

/// 완료 / 완료 취소. 반복 할 일을 완료하면 다음 할 일을 바로 위에 만든다.
pub fn toggle_in_file(
    path: &Path,
    line: usize,
    raw: &str,
    done: bool,
    today: NaiveDate,
    opts: WriteOptions,
) -> EditResult<RecurrenceOutcome> {
    let mut lines = read_lines(path)?;
    let idx = locate(&lines, line, raw)?;
    let current = clean_line(&lines[idx], idx).to_string();
    let was_done = split_task_line(&current)
        .map(|p| crate::model::TaskState::from_status(p.status) == crate::model::TaskState::Done)
        .unwrap_or(false);
    let updated = set_done_line(&current, done, today, opts)?;
    let mut outcome = RecurrenceOutcome::None;
    let mut next_line = None;
    if done && !was_done {
        match next_recurrence_line(&current, today)? {
            Ok(Some(n)) => {
                next_line = Some(n);
                outcome = RecurrenceOutcome::Created;
            }
            Ok(None) => {}
            Err(()) => outcome = RecurrenceOutcome::Unsupported,
        }
    }
    let original = lines[idx].clone();
    lines[idx] = rewrap(&original, idx, &updated);
    if let Some(n) = next_line {
        let cr = if original.ends_with('\r') { "\r" } else { "" };
        if idx == 0 && original.starts_with('\u{FEFF}') {
            lines[0] = format!("{updated}{cr}");
            lines.insert(0, format!("\u{FEFF}{n}{cr}"));
        } else {
            lines.insert(idx, format!("{n}{cr}"));
        }
    }
    write_atomic(path, lines.join("\n").as_bytes())?;
    Ok(outcome)
}

/// 마감 바꾸기 / 지우기
pub fn set_due_in_file(
    path: &Path,
    line: usize,
    raw: &str,
    due: Option<(NaiveDate, Option<NaiveTime>)>,
    opts: WriteOptions,
) -> EditResult<()> {
    let mut lines = read_lines(path)?;
    let idx = locate(&lines, line, raw)?;
    let current = clean_line(&lines[idx], idx).to_string();
    let updated = set_due_line(&current, due, opts)?;
    lines[idx] = rewrap(&lines[idx].clone(), idx, &updated);
    write_atomic(path, lines.join("\n").as_bytes())
        .map_err(EditError::from)
}

/// 설명 글이나 우선순위를 바꾼다. `None` 인 것은 그대로 둔다.
pub fn update_in_file(
    path: &Path,
    line: usize,
    raw: &str,
    text: Option<&str>,
    priority: Option<Priority>,
    global_filter: Option<&str>,
    opts: WriteOptions,
) -> EditResult<()> {
    let mut lines = read_lines(path)?;
    let idx = locate(&lines, line, raw)?;
    let mut updated = clean_line(&lines[idx], idx).to_string();
    if let Some(t) = text {
        updated = set_text_line(&updated, t, global_filter)?;
    }
    if let Some(p) = priority {
        updated = set_priority_line(&updated, p, opts)?;
    }
    lines[idx] = rewrap(&lines[idx].clone(), idx, &updated);
    write_atomic(path, lines.join("\n").as_bytes()).map_err(EditError::from)
}

/// 할 일 줄을 파일에서 지운다. 그 아래 들여쓴 줄(하위 할 일, 메모)은 남긴다.
pub fn delete_in_file(path: &Path, line: usize, raw: &str) -> EditResult<()> {
    let mut lines = read_lines(path)?;
    let idx = locate(&lines, line, raw)?;
    let removed = lines.remove(idx);
    if idx == 0 && removed.starts_with('\u{FEFF}') && let Some(first) = lines.first_mut() {
        first.insert(0, '\u{FEFF}');
    }
    write_atomic(path, lines.join("\n").as_bytes()).map_err(EditError::from)
}

/// 파일 끝에 줄을 붙인다. 파일이나 폴더가 없으면 만든다. 파일이 CRLF 를 쓰면 CRLF 로 붙인다.
pub fn append_line(path: &Path, line: &str) -> EditResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let existing = match std::fs::read(path) {
        Ok(b) => String::from_utf8(b).map_err(|_| EditError::Invalid("UTF-8 이 아닌 파일에는 쓰지 않습니다.".into()))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let eol = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = existing.clone();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(eol);
    }
    out.push_str(line);
    out.push_str(eol);
    write_atomic(path, out.as_bytes())?;
    Ok(())
}

/// 볼트 안 상대 경로를 절대 경로로. 볼트 밖을 가리키면 거절한다.
/// `{{date}}`(YYYY-MM-DD), `{{YYYY}}`, `{{MM}}`, `{{DD}}` 를 오늘 날짜로 바꾼다. `.md` 가 없으면 붙인다.
pub fn resolve_in_vault(root: &Path, rel: &str, today: NaiveDate) -> EditResult<PathBuf> {
    let rel = rel
        .trim()
        .replace("{{date}}", &today.format("%Y-%m-%d").to_string())
        .replace("{{YYYY}}", &today.format("%Y").to_string())
        .replace("{{MM}}", &today.format("%m").to_string())
        .replace("{{DD}}", &today.format("%d").to_string())
        .replace('\\', "/");
    let rel = rel.trim_matches('/');
    if rel.is_empty() {
        return Err(EditError::Invalid("새 할 일을 적을 파일 경로가 비어 있습니다.".into()));
    }
    let rel = if rel.to_ascii_lowercase().ends_with(".md") { rel.to_string() } else { format!("{rel}.md") };
    let p = Path::new(&rel);
    if p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(EditError::Invalid("새 할 일 파일은 볼트 안의 상대 경로여야 합니다.".into()));
    }
    Ok(root.join(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    const TODAY: &str = "2026-12-17";
    fn opts() -> WriteOptions {
        WriteOptions::default()
    }

    #[test]
    fn complete_and_uncomplete_emoji() {
        let l = "- [ ] 보고서 #업무 📅 2026-12-20 ^b1";
        let done = set_done_line(l, true, d(TODAY), opts()).unwrap();
        assert_eq!(done, "- [x] 보고서 #업무 📅 2026-12-20 ✅ 2026-12-17 ^b1");
        let back = set_done_line(&done, false, d(TODAY), opts()).unwrap();
        assert_eq!(back, l);
    }

    #[test]
    fn complete_dataview_and_no_stamp() {
        let l = "  * [/] spec [due:: 2026-12-20]";
        assert_eq!(set_done_line(l, true, d(TODAY), opts()).unwrap(), "  * [x] spec [due:: 2026-12-20] [completion:: 2026-12-17]");
        let o = WriteOptions { stamp_done: false, ..opts() };
        assert_eq!(set_done_line(l, true, d(TODAY), o).unwrap(), "  * [x] spec [due:: 2026-12-20]");
        // 필드가 없는 할 일은 기본 표기를 쓴다
        let o = WriteOptions { default_style: FieldStyle::Dataview, ..opts() };
        assert_eq!(set_done_line("- [ ] plain", true, d(TODAY), o).unwrap(), "- [x] plain [completion:: 2026-12-17]");
    }

    #[test]
    fn recurrence_next_line() {
        let l = "- [ ] 주간 회의 🔁 every week ⏳ 2026-12-16 📅 2026-12-18 ^w";
        let n = next_recurrence_line(l, d(TODAY)).unwrap().unwrap().unwrap();
        assert_eq!(n, "- [ ] 주간 회의 🔁 every week ⏳ 2026-12-23 📅 2026-12-25");
        let l = "- [x] 물 주기 🔁 every 3 days when done ➕ 2026-12-01 📅 2026-12-10 ✅ 2026-12-17";
        let n = next_recurrence_line(l, d(TODAY)).unwrap().unwrap().unwrap();
        assert_eq!(n, "- [ ] 물 주기 🔁 every 3 days when done ➕ 2026-12-17 📅 2026-12-20");
        let l = "- [ ] dv [repeat:: every month] [due:: 2027-01-31T09:00]";
        let n = next_recurrence_line(l, d(TODAY)).unwrap().unwrap().unwrap();
        assert_eq!(n, "- [ ] dv [repeat:: every month] [due:: 2027-02-28T09:00]");
        assert_eq!(next_recurrence_line("- [ ] a 🔁 every weekday 📅 2026-12-18", d(TODAY)).unwrap(), Err(()));
        assert_eq!(next_recurrence_line("- [ ] a 📅 2026-12-18", d(TODAY)).unwrap(), Ok(None));
    }

    #[test]
    fn set_due_variants() {
        let o = opts();
        let t = NaiveTime::from_hms_opt(14, 30, 0);
        assert_eq!(set_due_line("- [ ] a 📅 2026-12-20", Some((d("2026-12-21"), None)), o).unwrap(), "- [ ] a 📅 2026-12-21");
        assert_eq!(set_due_line("- [ ] a ⏫ 📅 2026-12-20", Some((d("2026-12-21"), t)), o).unwrap(), "- [ ] a ⏰ 14:30 ⏫ 📅 2026-12-21");
        assert_eq!(set_due_line("- [ ] a ⏰ 9:00 📅 2026-12-20", Some((d("2026-12-21"), t)), o).unwrap(), "- [ ] a ⏰ 14:30 📅 2026-12-21");
        assert_eq!(set_due_line("- [ ] a ⏰ 9:00 📅 2026-12-20", Some((d("2026-12-21"), None)), o).unwrap(), "- [ ] a 📅 2026-12-21");
        assert_eq!(set_due_line("- [ ] a ^id", Some((d("2026-12-21"), t)), o).unwrap(), "- [ ] a ⏰ 14:30 📅 2026-12-21 ^id");
        assert_eq!(set_due_line("- [ ] a [due:: 2026-12-20]", Some((d("2026-12-21"), t)), o).unwrap(), "- [ ] a [due:: 2026-12-21T14:30]");
        assert_eq!(set_due_line("- [ ] a [priority:: low]", Some((d("2026-12-21"), None)), o).unwrap(), "- [ ] a [priority:: low] [due:: 2026-12-21]");
        assert_eq!(set_due_line("- [ ] a ⏰ 9:00 📅 2026-12-20 ✅ 2026-12-17", None, o).unwrap(), "- [ ] a ✅ 2026-12-17");
        assert_eq!(set_due_line("- [ ] a", None, o).unwrap(), "- [ ] a");
    }

    #[test]
    fn new_task_lines() {
        let t = NewTask {
            text: " 장보기\n우유 ".into(),
            due: Some(d("2026-12-20")),
            due_time: NaiveTime::from_hms_opt(18, 0, 0),
            priority: Priority::High,
            created: Some(d(TODAY)),
        };
        assert_eq!(build_task_line(&t, FieldStyle::Emoji, None).unwrap(), "- [ ] 장보기 우유 ⏰ 18:00 ⏫ ➕ 2026-12-17 📅 2026-12-20");
        assert_eq!(
            build_task_line(&t, FieldStyle::Dataview, Some("#task")).unwrap(),
            "- [ ] #task 장보기 우유 [priority:: high] [created:: 2026-12-17] [due:: 2026-12-20T18:00]"
        );
        assert!(build_task_line(&NewTask::default(), FieldStyle::Emoji, None).is_err());
        // 새 줄은 다시 읽었을 때 같은 값이어야 한다
        let line = build_task_line(&t, FieldStyle::Emoji, None).unwrap();
        let f = parse_fields(&line[6..], None);
        assert_eq!((f.text.as_str(), f.due, f.due_time, f.priority), ("장보기 우유", t.due, t.due_time, Priority::High));
    }

    #[test]
    fn file_toggle_preserves_everything_else() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.md");
        let original = "\u{FEFF}# 제목\r\n- [ ] one 📅 2026-12-20\r\n  - [ ] two\r\n끝";
        std::fs::write(&p, original).unwrap();
        toggle_in_file(&p, 2, "  - [ ] two", true, d(TODAY), opts()).unwrap();
        let after = std::fs::read_to_string(&p).unwrap();
        assert_eq!(after, "\u{FEFF}# 제목\r\n- [ ] one 📅 2026-12-20\r\n  - [x] two ✅ 2026-12-17\r\n끝");
        // 임시 파일이 남지 않는다
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn file_line_moved_or_changed() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.md");
        std::fs::write(&p, "새 줄\n- [ ] one\n- [ ] two\n").unwrap();
        // 줄 번호가 하나 밀렸지만 같은 줄이 하나뿐이면 찾아서 고친다
        set_due_in_file(&p, 0, "- [ ] one", Some((d("2026-12-24"), None)), opts()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "새 줄\n- [ ] one 📅 2026-12-24\n- [ ] two\n");
        // 내용이 바뀐 줄은 고치지 않는다
        let e = toggle_in_file(&p, 1, "- [ ] one", true, d(TODAY), opts()).unwrap_err();
        assert!(matches!(e, EditError::Conflict));
        // 같은 줄이 둘이면 줄 번호가 맞을 때만
        std::fs::write(&p, "- [ ] dup\n- [ ] dup\n").unwrap();
        toggle_in_file(&p, 1, "- [ ] dup", true, d(TODAY), opts()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "- [ ] dup\n- [x] dup ✅ 2026-12-17\n");
        let e = toggle_in_file(&p, 5, "- [ ] dup2", true, d(TODAY), opts()).unwrap_err();
        assert!(matches!(e, EditError::Conflict));
    }

    #[test]
    fn file_recurring_inserts_above() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.md");
        std::fs::write(&p, "- [ ] 운동 🔁 every day 📅 2026-12-17\n").unwrap();
        let o = toggle_in_file(&p, 0, "- [ ] 운동 🔁 every day 📅 2026-12-17", true, d(TODAY), opts()).unwrap();
        assert_eq!(o, RecurrenceOutcome::Created);
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "- [ ] 운동 🔁 every day 📅 2026-12-18\n- [x] 운동 🔁 every day 📅 2026-12-17 ✅ 2026-12-17\n"
        );
        // 이미 완료된 걸 다시 완료해도 새로 만들지 않는다
        let o = toggle_in_file(&p, 1, "- [x] 운동 🔁 every day 📅 2026-12-17 ✅ 2026-12-17", true, d(TODAY), opts()).unwrap();
        assert_eq!(o, RecurrenceOutcome::None);
    }

    #[test]
    fn append_creates_and_respects_crlf() {
        let dir = tempfile::tempdir().unwrap();
        let p = resolve_in_vault(dir.path(), "Daily/{{date}}", d(TODAY)).unwrap();
        assert!(p.ends_with("Daily/2026-12-17.md"));
        append_line(&p, "- [ ] a").unwrap();
        append_line(&p, "- [ ] b").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "- [ ] a\n- [ ] b\n");
        let q = dir.path().join("crlf.md");
        std::fs::write(&q, "x\r\ny").unwrap();
        append_line(&q, "- [ ] c").unwrap();
        assert_eq!(std::fs::read_to_string(&q).unwrap(), "x\r\ny\r\n- [ ] c\r\n");
        for bad in ["../out", "a/../../b", "", "  "] {
            assert!(resolve_in_vault(dir.path(), bad, d(TODAY)).is_err(), "{bad}");
        }
    }

    #[test]
    fn edit_text_keeps_fields() {
        let l = "- [ ] 보고서 #업무 ⏰ 10:30 ⏫ 📅 2026-12-20 ^b1";
        assert_eq!(
            set_text_line(l, "  주간 보고서\n보내기 #업무 ", None).unwrap(),
            "- [ ] 주간 보고서 보내기 #업무 ⏰ 10:30 ⏫ 📅 2026-12-20 ^b1"
        );
        // 글 사이에 낀 필드는 글 뒤로 모은다
        assert_eq!(set_text_line("- [ ] a 📅 2026-12-20 b", "c", None).unwrap(), "- [ ] c 📅 2026-12-20");
        // Dataview 필드, 알 수 없는 필드는 글의 일부
        assert_eq!(
            set_text_line("* [ ] spec [due:: 2026-12-20] [priority:: high]", "spec v2", None).unwrap(),
            "* [ ] spec v2 [due:: 2026-12-20] [priority:: high]"
        );
        // 전역 필터는 지켜 준다
        assert_eq!(set_text_line("- [ ] #task 빨래 📅 2026-12-20", "빨래 개기", Some("#task")).unwrap(), "- [ ] #task 빨래 개기 📅 2026-12-20");
        assert!(matches!(set_text_line(l, "   ", None), Err(EditError::Invalid(_))));
        assert!(matches!(set_text_line("그냥 글", "x", None), Err(EditError::NotATask)));
    }

    #[test]
    fn edit_priority() {
        let o = opts();
        assert_eq!(set_priority_line("- [ ] a 📅 2026-12-20", Priority::High, o).unwrap(), "- [ ] a ⏫ 📅 2026-12-20");
        assert_eq!(set_priority_line("- [ ] a ⏰ 09:00 📅 2026-12-20", Priority::Low, o).unwrap(), "- [ ] a ⏰ 09:00 🔽 📅 2026-12-20");
        assert_eq!(set_priority_line("- [ ] a ⏫ 📅 2026-12-20", Priority::Lowest, o).unwrap(), "- [ ] a ⏬ 📅 2026-12-20");
        assert_eq!(set_priority_line("- [ ] a ⏫ 📅 2026-12-20", Priority::Normal, o).unwrap(), "- [ ] a 📅 2026-12-20");
        assert_eq!(set_priority_line("- [ ] a ^id", Priority::Medium, o).unwrap(), "- [ ] a 🔼 ^id");
        assert_eq!(set_priority_line("- [ ] a", Priority::Highest, o).unwrap(), "- [ ] a 🔺");
        assert_eq!(
            set_priority_line("- [ ] a [due:: 2026-12-20] [priority:: low]", Priority::High, o).unwrap(),
            "- [ ] a [due:: 2026-12-20] [priority:: high]"
        );
        let dv = WriteOptions { default_style: FieldStyle::Dataview, ..o };
        assert_eq!(set_priority_line("- [ ] a", Priority::High, dv).unwrap(), "- [ ] a [priority:: high]");
    }

    #[test]
    fn file_update_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.md");
        std::fs::write(&p, "\u{FEFF}- [ ] 첫째 📅 2026-12-20\r\n  - 메모\r\n- [ ] 둘째\r\n").unwrap();
        update_in_file(&p, 0, "- [ ] 첫째 📅 2026-12-20", Some("첫째 일"), Some(Priority::High), None, opts()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "\u{FEFF}- [ ] 첫째 일 ⏫ 📅 2026-12-20\r\n  - 메모\r\n- [ ] 둘째\r\n");
        // 바뀐 줄을 가리키면 고치지 않는다
        let e = update_in_file(&p, 0, "- [ ] 첫째 📅 2026-12-20", Some("x"), None, None, opts()).unwrap_err();
        assert!(matches!(e, EditError::Conflict));
        delete_in_file(&p, 2, "- [ ] 둘째").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "\u{FEFF}- [ ] 첫째 일 ⏫ 📅 2026-12-20\r\n  - 메모\r\n");
        // 첫 줄을 지우면 BOM 은 다음 줄로 옮긴다. 하위 줄은 남긴다.
        delete_in_file(&p, 0, "- [ ] 첫째 일 ⏫ 📅 2026-12-20").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "\u{FEFF}  - 메모\r\n");
        assert!(matches!(delete_in_file(&p, 0, "- [ ] 없음").unwrap_err(), EditError::Conflict));
    }
}
