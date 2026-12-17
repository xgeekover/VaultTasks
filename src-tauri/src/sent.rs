//! 이미 띄운 알림 기록. 앱을 껐다 켜도 같은 알림이 다시 뜨지 않게 파일에 남긴다.
//! 45일이 지난 기록은 지운다.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{NaiveDateTime, TimeDelta};

const KEEP_DAYS: i64 = 45;

pub struct SentLog {
    path: PathBuf,
    /// 키 → 띄운 시각 (로컬, 초)
    map: HashMap<String, i64>,
}

impl SentLog {
    pub fn load(path: PathBuf) -> Self {
        let map = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self { path, map }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    pub fn insert(&mut self, key: &str, at: NaiveDateTime) {
        self.map.insert(key.to_string(), at.and_utc().timestamp());
        let cutoff = (at - TimeDelta::days(KEEP_DAYS)).and_utc().timestamp();
        self.map.retain(|_, t| *t >= cutoff);
    }

    pub fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec(&self.map)
            && let Err(e) = vaulttasks_core::edit::write_atomic(&self.path, &bytes) {
                eprintln!("알림 기록 저장 실패: {e}");
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_recent_and_survives_reload() {
        let dir = std::env::temp_dir().join(format!("vaulttasks-sent-{}", std::process::id()));
        let path = dir.join("s.json");
        let t = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let mut log = SentLog::load(path.clone());
        log.insert("old", t("2026-10-01 09:00"));
        log.insert("new", t("2026-12-17 09:00"));
        assert!(!log.contains("old"));
        log.save();
        let again = SentLog::load(path);
        assert!(again.contains("new"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
