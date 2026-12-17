//! 작은 도우미: 안정적인 해시, 시각 해석, URI 인코딩.

use chrono::{NaiveDate, NaiveTime};

/// FNV-1a 64비트. 표준 라이브러리 해시는 버전마다 바뀔 수 있어서,
/// 알림 기록처럼 파일에 남는 키에는 이것을 쓴다.
pub fn fnv1a(parts: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h ^= 0x1f;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        for b in p.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// `"9:05"`, `"09:05"`, `"21:30"` → 시각
pub fn parse_hm(s: &str) -> Option<NaiveTime> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.get(..2).unwrap_or(m).parse().ok()?;
    NaiveTime::from_hms_opt(h, m, 0)
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// `2026-12-20`, `2026-12-20T14:30`, `2026-12-20 14:30` → (날짜, 시각)
pub fn parse_date_time(s: &str) -> Option<(NaiveDate, Option<NaiveTime>)> {
    let s = s.trim();
    let d = parse_date(s.get(..10)?)?;
    let rest = s[10..].trim_start_matches(['T', ' ']);
    if rest.is_empty() {
        return Some((d, None));
    }
    Some((d, parse_hm(rest)))
}

/// encodeURIComponent 와 같은 규칙. Obsidian URI 는 공백을 `+` 가 아닌 `%20` 으로 받아야 한다.
pub fn uri_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_is_stable() {
        // 값이 바뀌면 사용자의 알림 기록이 무효가 되므로 고정한다.
        assert_eq!(fnv1a(&["a"]), "af63dc4c8601ec8c");
        assert_ne!(fnv1a(&["ab", "c"]), fnv1a(&["a", "bc"]));
    }

    #[test]
    fn hm_and_datetime() {
        assert_eq!(parse_hm("9:05"), NaiveTime::from_hms_opt(9, 5, 0));
        assert_eq!(parse_hm("24:00"), None);
        let (d, t) = parse_date_time("2026-12-20T14:30").unwrap();
        assert_eq!(d.to_string(), "2026-12-20");
        assert_eq!(t, NaiveTime::from_hms_opt(14, 30, 0));
        assert_eq!(parse_date_time("2026-12-20").unwrap().1, None);
        assert!(parse_date_time("2026-13-01").is_none());
    }

    #[test]
    fn uri_encoding() {
        assert_eq!(uri_component("업무/주간 보고.md"), "%EC%97%85%EB%AC%B4%2F%EC%A3%BC%EA%B0%84%20%EB%B3%B4%EA%B3%A0.md");
        assert_eq!(uri_component("a+b&c"), "a%2Bb%26c");
    }
}
