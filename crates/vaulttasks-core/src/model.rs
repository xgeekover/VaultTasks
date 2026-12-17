//! 화면과 알림이 함께 쓰는 할 일 모델.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

/// 체크박스 안의 글자로 정한 상태. Obsidian Tasks 플러그인 기본 규칙을 따른다.
/// `[ ]` 할 일, `[/]` 진행 중, `[x]`·`[X]` 완료, `[-]` 취소. 그 밖의 글자(`>`, `!`, `?` …)는 할 일로 본다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    Open,
    InProgress,
    Done,
    Cancelled,
}

impl TaskState {
    pub fn from_status(c: char) -> Self {
        match c {
            'x' | 'X' => Self::Done,
            '-' => Self::Cancelled,
            '/' => Self::InProgress,
            _ => Self::Open,
        }
    }

    /// 아직 해야 하는 일인지 (알림 대상)
    pub fn is_active(self) -> bool {
        matches!(self, Self::Open | Self::InProgress)
    }
}

/// Tasks 플러그인 우선순위. 순서: 가장 높음 > 높음 > 중간 > 없음 > 낮음 > 가장 낮음.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    Lowest,
    Low,
    #[default]
    Normal,
    Medium,
    High,
    Highest,
}

impl Priority {
    pub fn emoji(self) -> Option<&'static str> {
        match self {
            Self::Highest => Some("🔺"),
            Self::High => Some("⏫"),
            Self::Medium => Some("🔼"),
            Self::Normal => None,
            Self::Low => Some("🔽"),
            Self::Lowest => Some("⏬"),
        }
    }

    pub fn from_emoji(s: &str) -> Option<Self> {
        Some(match s.trim_end_matches('\u{FE0F}') {
            "🔺" => Self::Highest,
            "⏫" => Self::High,
            "🔼" => Self::Medium,
            "🔽" => Self::Low,
            "⏬" => Self::Lowest,
            _ => return None,
        })
    }

    /// Dataview `[priority:: high]` 값
    pub fn from_word(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "highest" => Self::Highest,
            "high" => Self::High,
            "medium" => Self::Medium,
            "low" => Self::Low,
            "lowest" => Self::Lowest,
            "none" | "normal" | "" => Self::Normal,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Highest => "highest",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Normal => "none",
            Self::Low => "low",
            Self::Lowest => "lowest",
        }
    }
}

/// 날짜를 어떤 표기로 적었는지. 새 필드를 넣을 때 같은 표기를 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FieldStyle {
    /// Tasks 플러그인 이모지: `📅 2026-12-20`
    #[default]
    Emoji,
    /// Dataview 인라인 필드: `[due:: 2026-12-20]`
    Dataview,
}

/// 마크다운 한 줄에서 읽은 할 일.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// 이번 스캔 안에서만 쓰는 식별자 (볼트·파일·줄 번호·원문으로 만든다)
    pub id: String,
    /// 줄이 옮겨져도 같은 값: 알림 중복 방지에 쓴다 (볼트·파일·내용·마감)
    pub key: String,
    /// 설정의 볼트 목록에서 몇 번째인지
    pub vault: usize,
    /// 볼트 안 상대 경로, `/` 구분
    pub path: String,
    /// 0부터 센 줄 번호
    pub line: usize,
    /// 줄 원문 (줄바꿈 문자 제외). 쓰기 전에 파일이 바뀌지 않았는지 확인하는 데 쓴다.
    pub raw: String,
    pub status: String,
    pub state: TaskState,
    /// 날짜·우선순위 같은 필드를 뺀 설명 (마크다운 그대로)
    pub text: String,
    pub tags: Vec<String>,
    pub due: Option<NaiveDate>,
    #[serde(with = "hm_opt", default)]
    pub due_time: Option<NaiveTime>,
    pub scheduled: Option<NaiveDate>,
    pub start: Option<NaiveDate>,
    pub created: Option<NaiveDate>,
    pub done: Option<NaiveDate>,
    pub cancelled: Option<NaiveDate>,
    pub priority: Priority,
    pub recurrence: Option<String>,
    /// 위쪽 가장 가까운 제목
    pub heading: Option<String>,
    pub style: FieldStyle,
    /// 들여쓰기 깊이 (하위 할 일 표시용)
    pub depth: usize,
}

impl Task {
    /// 시각까지 붙인 마감. 시각이 없으면 `None`.
    pub fn due_at(&self) -> Option<NaiveDateTime> {
        Some(self.due?.and_time(self.due_time?))
    }
}

/// `Option<NaiveTime>` 을 `"14:30"` 으로 주고받는다.
pub mod hm_opt {
    use chrono::NaiveTime;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(t: &Option<NaiveTime>, s: S) -> Result<S::Ok, S::Error> {
        match t {
            Some(t) => s.serialize_str(&t.format("%H:%M").to_string()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<NaiveTime>, D::Error> {
        let v: Option<String> = Option::deserialize(d)?;
        Ok(v.and_then(|s| crate::util::parse_hm(&s)))
    }
}
