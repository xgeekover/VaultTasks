//! 설정을 OS 앱 설정 폴더의 JSON 파일로 저장한다.
//! Windows `%APPDATA%\dev.vaulttasks.desktop\settings.json`,
//! macOS `~/Library/Application Support/dev.vaulttasks.desktop/settings.json`,
//! Linux `~/.config/dev.vaulttasks.desktop/settings.json`.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use vaulttasks_core::{ReminderSettings, WriteOptions, edit::write_atomic};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub const THEMES: [&str; 7] = ["system", "light", "dark", "midnight", "aurora", "paper", "forest"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// "system" | "ko" | "en"
    pub language: String,
    /// 볼트 폴더 (절대 경로)
    pub vaults: Vec<String>,
    /// 건너뛸 폴더 (볼트 기준 상대 경로)
    pub exclude: Vec<String>,
    /// 이 낱말이 있는 할 일만 모은다 (예: `#task`). 빈 값이면 모두.
    pub global_filter: String,
    /// 새 할 일을 적을 볼트 (vaults 의 순번)
    pub inbox_vault: usize,
    /// 새 할 일을 적을 파일 (볼트 기준). `{{date}}` 는 오늘 날짜.
    pub inbox_path: String,
    pub write: WriteOptions,
    /// 새 할 일에 생성 날짜를 붙인다
    pub add_created_date: bool,
    pub reminders: ReminderSettings,
    pub sound: bool,

    pub theme: String,
    /// 강조색 `#rrggbb`. 빈 값이면 테마 기본.
    pub accent: String,
    /// 배경 불투명도 20~100 (%)
    pub opacity: u32,
    /// 글자 크기 85~130 (%)
    pub font_scale: u32,
    pub compact: bool,
    pub show_path: bool,
    pub show_done_today: bool,
    /// "예정" 탭에 보일 날 수
    pub upcoming_days: u32,

    /// "normal" | "top" (항상 위) | "bottom" (바탕화면 위에 고정)
    pub window_level: String,
    pub skip_taskbar: bool,
    pub autostart: bool,
    pub close_to_tray: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            vaults: Vec::new(),
            exclude: vec!["Templates".into()],
            global_filter: String::new(),
            inbox_vault: 0,
            inbox_path: "Inbox.md".into(),
            write: WriteOptions::default(),
            add_created_date: false,
            reminders: ReminderSettings::default(),
            sound: true,
            theme: "system".into(),
            accent: String::new(),
            opacity: 88,
            font_scale: 100,
            compact: false,
            show_path: true,
            show_done_today: true,
            upcoming_days: 7,
            window_level: "normal".into(),
            skip_taskbar: false,
            autostart: false,
            close_to_tray: true,
        }
    }
}

pub struct Store {
    path: PathBuf,
    settings: Mutex<AppSettings>,
}

impl Store {
    pub fn load(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = app.path().app_config_dir()?;
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("settings.json");
        // 파일이 깨져도 앱은 떠야 한다: 기본값으로 시작하고 깨진 파일은 보관한다.
        let mut settings = match std::fs::read_to_string(&path) {
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|_| {
                let _ = std::fs::rename(&path, dir.join("settings.broken.json"));
                AppSettings::default()
            }),
            Err(_) => AppSettings::default(),
        };
        sanitize(&mut settings);
        Ok(Self { path, settings: Mutex::new(settings) })
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn save(&self, mut s: AppSettings) -> std::io::Result<AppSettings> {
        sanitize(&mut s);
        write_atomic(&self.path, &serde_json::to_vec_pretty(&s)?)?;
        if let Ok(mut g) = self.settings.lock() {
            *g = s.clone();
        }
        Ok(s)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// 손으로 고친 파일이나 이상한 값이 앱을 망가뜨리지 않게 고친다.
pub fn sanitize(s: &mut AppSettings) {
    if !["system", "ko", "en"].contains(&s.language.as_str()) {
        s.language = "system".into();
    }
    let mut seen = Vec::new();
    s.vaults.retain(|v| {
        let v = v.trim().to_string();
        if v.is_empty() || seen.contains(&v) {
            false
        } else {
            seen.push(v);
            true
        }
    });
    s.vaults = seen;
    s.exclude = s.exclude.iter().map(|e| e.trim().trim_matches('/').to_string()).filter(|e| !e.is_empty()).collect();
    s.global_filter = s.global_filter.trim().to_string();
    if s.global_filter.contains(char::is_whitespace) {
        s.global_filter = s.global_filter.split_whitespace().next().unwrap_or("").to_string();
    }
    if s.inbox_vault >= s.vaults.len().max(1) {
        s.inbox_vault = 0;
    }
    if s.inbox_path.trim().is_empty() {
        s.inbox_path = "Inbox.md".into();
    }
    s.reminders.sanitize();
    if !THEMES.contains(&s.theme.as_str()) {
        s.theme = "system".into();
    }
    let hex = s.accent.trim();
    let valid_hex = hex.len() == 7 && hex.starts_with('#') && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
    s.accent = if valid_hex { hex.to_ascii_lowercase() } else { String::new() };
    s.opacity = s.opacity.clamp(20, 100);
    s.font_scale = s.font_scale.clamp(85, 130);
    s.upcoming_days = s.upcoming_days.clamp(1, 60);
    if !["normal", "top", "bottom"].contains(&s.window_level.as_str()) {
        s.window_level = "normal".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_fixes_bad_values() {
        let mut s = AppSettings {
            theme: "neon".into(),
            accent: "red".into(),
            opacity: 5,
            vaults: vec![" /a ".into(), "/a".into(), "".into(), "/b".into()],
            inbox_vault: 9,
            global_filter: " #task extra".into(),
            window_level: "x".into(),
            ..Default::default()
        };
        sanitize(&mut s);
        assert_eq!(s.theme, "system");
        assert_eq!(s.accent, "");
        assert_eq!(s.opacity, 20);
        assert_eq!(s.vaults, vec!["/a", "/b"]);
        assert_eq!(s.inbox_vault, 0);
        assert_eq!(s.global_filter, "#task");
        assert_eq!(s.window_level, "normal");
    }

    #[test]
    fn old_or_partial_file_loads_with_defaults() {
        let s: AppSettings = serde_json::from_str(r#"{"theme":"dark","reminders":{"atTime":"08:30"}}"#).unwrap();
        assert_eq!(s.theme, "dark");
        assert_eq!(s.reminders.at_time, "08:30");
        assert_eq!(s.reminders.days_before, vec![1, 0]);
        assert_eq!(s.opacity, 88);
    }
}
