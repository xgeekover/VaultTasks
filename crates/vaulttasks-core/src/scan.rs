//! 볼트 폴더를 훑어 할 일을 모은다. 파일마다 (수정 시각, 크기) 로 캐시해서
//! 바뀐 파일만 다시 읽는다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::model::Task;
use crate::parse::{ParsedTask, parse_document};
use crate::util::fnv1a;

/// 너무 큰 파일은 할 일 목록이 아닐 가능성이 높아 건너뛴다.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultSpec {
    pub root: PathBuf,
    /// Obsidian 이 쓰는 볼트 이름 = 폴더 이름
    pub name: String,
}

impl VaultSpec {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "vault".into());
        Self { root, name }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScanOptions {
    pub global_filter: Option<String>,
    /// 건너뛸 폴더 (볼트 기준 상대 경로, 예: `Templates`, `Archive/2025`)
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub tasks: Vec<Task>,
    pub files: usize,
    pub errors: Vec<String>,
    pub millis: u64,
}

struct CacheEntry {
    modified: Option<SystemTime>,
    len: u64,
    tasks: Vec<ParsedTask>,
}

#[derive(Default)]
pub struct Scanner {
    cache: HashMap<PathBuf, CacheEntry>,
    options: ScanOptions,
}

/// 경로를 볼트 기준 `/` 구분 상대 경로로
fn rel_path(root: &Path, p: &Path) -> String {
    let r = p.strip_prefix(root).unwrap_or(p);
    r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

fn excluded(rel: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|e| {
        let e = e.trim().trim_matches('/').replace('\\', "/");
        !e.is_empty() && (rel == e || rel.starts_with(&format!("{e}/")))
    })
}

impl Scanner {
    pub fn new() -> Self {
        Self::default()
    }

    /// 모든 볼트를 훑는다. 옵션이 바뀌면 캐시를 비운다.
    pub fn scan(&mut self, vaults: &[VaultSpec], options: &ScanOptions) -> ScanResult {
        let started = Instant::now();
        if *options != self.options {
            self.cache.clear();
            self.options = options.clone();
        }
        let gf = options.global_filter.as_deref().map(str::trim).filter(|g| !g.is_empty());
        let mut result = ScanResult::default();
        let mut seen: HashMap<PathBuf, ()> = HashMap::new();

        for (vi, vault) in vaults.iter().enumerate() {
            if !vault.root.is_dir() {
                result.errors.push(format!("볼트 폴더를 찾을 수 없음: {}", vault.root.display()));
                continue;
            }
            let walker = WalkDir::new(&vault.root).follow_links(false).into_iter().filter_entry(|e| {
                if e.depth() == 0 {
                    return true;
                }
                let name = e.file_name().to_string_lossy();
                if name.starts_with('.') {
                    return false; // .obsidian, .trash, .git …
                }
                if e.file_type().is_dir() {
                    return !excluded(&rel_path(&vault.root, e.path()), &options.exclude);
                }
                true
            });
            for entry in walker {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        result.errors.push(e.to_string());
                        continue;
                    }
                };
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                    continue;
                }
                let meta = match entry.metadata() {
                    Ok(m) => m,
                    Err(e) => {
                        result.errors.push(e.to_string());
                        continue;
                    }
                };
                if meta.len() > MAX_FILE_BYTES {
                    continue;
                }
                result.files += 1;
                seen.insert(path.to_path_buf(), ());
                let modified = meta.modified().ok();
                let fresh = self.cache.get(path).is_some_and(|c| c.modified == modified && c.len == meta.len() && modified.is_some());
                if !fresh {
                    let parsed = match std::fs::read(path) {
                        Ok(bytes) => parse_document(&String::from_utf8_lossy(&bytes), gf),
                        Err(e) => {
                            result.errors.push(format!("{}: {e}", path.display()));
                            continue;
                        }
                    };
                    self.cache.insert(path.to_path_buf(), CacheEntry { modified, len: meta.len(), tasks: parsed });
                }
                let rel = rel_path(&vault.root, path);
                for p in &self.cache[path].tasks {
                    result.tasks.push(to_task(vi, vault, &rel, p));
                }
            }
        }
        self.cache.retain(|k, _| seen.contains_key(k));
        result.millis = started.elapsed().as_millis() as u64;
        result
    }
}

fn to_task(vi: usize, vault: &VaultSpec, rel: &str, p: &ParsedTask) -> Task {
    let f = &p.fields;
    let due = f.due.map(|d| d.to_string()).unwrap_or_default();
    let time = f.due_time.map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
    Task {
        id: fnv1a(&[&vi.to_string(), rel, &p.line.to_string(), &p.raw]),
        key: fnv1a(&[&vault.name, rel, &f.text, &due, &time]),
        vault: vi,
        path: rel.to_string(),
        line: p.line,
        raw: p.raw.clone(),
        status: p.status.to_string(),
        state: p.state,
        text: f.text.clone(),
        tags: f.tags.clone(),
        due: f.due,
        due_time: f.due_time,
        scheduled: f.scheduled,
        start: f.start,
        created: f.created,
        done: f.done,
        cancelled: f.cancelled,
        priority: f.priority,
        recurrence: f.recurrence.clone(),
        heading: p.heading.clone(),
        style: f.style,
        depth: p.depth,
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;
    pub fn to_task(v: &VaultSpec, p: &ParsedTask) -> Task {
        super::to_task(0, v, "x.md", p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_vault_skipping_hidden_and_excluded() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("My Vault");
        for (p, c) in [
            ("a.md", "- [ ] a 📅 2026-12-20\n"),
            ("sub/b.md", "- [x] b\n- [ ] c\n"),
            (".obsidian/x.md", "- [ ] hidden\n"),
            ("Templates/t.md", "- [ ] template\n"),
            ("note.txt", "- [ ] not md\n"),
        ] {
            let path = root.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, c).unwrap();
        }
        let vault = VaultSpec::new(&root);
        assert_eq!(vault.name, "My Vault");
        let opts = ScanOptions { exclude: vec!["Templates".into()], ..Default::default() };
        let mut s = Scanner::new();
        let r = s.scan(std::slice::from_ref(&vault), &opts);
        let mut got: Vec<_> = r.tasks.iter().map(|t| (t.path.as_str(), t.text.as_str())).collect();
        got.sort();
        assert_eq!(got, vec![("a.md", "a"), ("sub/b.md", "b"), ("sub/b.md", "c")]);
        assert_eq!(r.files, 2);

        // 파일이 바뀌면 다시 읽는다 (크기가 달라지게 고침)
        std::fs::write(root.join("a.md"), "- [ ] a2 changed\n").unwrap();
        let r = s.scan(std::slice::from_ref(&vault), &opts);
        assert!(r.tasks.iter().any(|t| t.text == "a2 changed"));
        // 사라진 볼트는 오류로 알린다
        let r = s.scan(&[VaultSpec::new(dir.path().join("none"))], &opts);
        assert_eq!(r.errors.len(), 1);
    }

    #[test]
    fn key_survives_line_moves_but_not_due_change() {
        let v = VaultSpec::new("/v");
        let mut docs = parse_document("- [ ] a 📅 2026-12-20\n", None);
        let t1 = to_task(0, &v, "x.md", &docs[0]);
        docs = parse_document("\n\n- [ ] a 📅 2026-12-20\n", None);
        let t2 = to_task(0, &v, "x.md", &docs[0]);
        assert_eq!(t1.key, t2.key);
        assert_ne!(t1.id, t2.id);
        docs = parse_document("- [ ] a 📅 2026-12-21\n", None);
        assert_ne!(to_task(0, &v, "x.md", &docs[0]).key, t1.key);
    }
}
