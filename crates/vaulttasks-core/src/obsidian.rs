//! Obsidian 연동: 설치된 Obsidian 이 기억하는 볼트 목록 읽기, 파일 여는 URI 만들기.

use std::path::{Path, PathBuf};

use crate::util::uri_component;

/// `obsidian.json` 에서 볼트 폴더 목록을 읽는다.
/// 형식: `{"vaults":{"<id>":{"path":"/home/me/Notes","ts":1700000000000,"open":true}}}`
/// 최근에 연 순서로 돌려준다.
pub fn vaults_from_config(json: &str) -> Vec<PathBuf> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let Some(map) = v.get("vaults").and_then(|x| x.as_object()) else { return Vec::new() };
    let mut items: Vec<(i64, PathBuf)> = map
        .values()
        .filter_map(|e| {
            let p = e.get("path")?.as_str()?;
            let ts = e.get("ts").and_then(|t| t.as_i64()).unwrap_or(0);
            Some((ts, PathBuf::from(p)))
        })
        .collect();
    items.sort_by_key(|(ts, _)| std::cmp::Reverse(*ts));
    items.into_iter().map(|(_, p)| p).collect()
}

/// OS 별로 `obsidian.json` 이 있을 수 있는 곳.
/// `config_dir`: Linux `~/.config`, macOS `~/Library/Application Support`, Windows `%APPDATA%`.
pub fn config_candidates(config_dir: &Path, home: &Path) -> Vec<PathBuf> {
    vec![
        config_dir.join("obsidian").join("obsidian.json"),
        // Linux Flatpak / Snap 설치
        home.join(".var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json"),
        home.join("snap/obsidian/current/.config/obsidian/obsidian.json"),
    ]
}

/// 볼트의 파일을 Obsidian 에서 여는 URI
pub fn open_uri(vault_name: &str, rel_path: &str) -> String {
    format!("obsidian://open?vault={}&file={}", uri_component(vault_name), uri_component(rel_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_vault_list_newest_first() {
        let j = r#"{"vaults":{"a":{"path":"/old","ts":1},"b":{"path":"/new","ts":5,"open":true},"c":{"ts":9}}}"#;
        assert_eq!(vaults_from_config(j), vec![PathBuf::from("/new"), PathBuf::from("/old")]);
        assert!(vaults_from_config("not json").is_empty());
    }

    #[test]
    fn uri() {
        assert_eq!(open_uri("My Vault", "업무/할 일.md"), "obsidian://open?vault=My%20Vault&file=%EC%97%85%EB%AC%B4%2F%ED%95%A0%20%EC%9D%BC.md");
    }
}
