//! 명령줄 도구: 볼트의 할 일 목록과 지금 뜰 알림을 확인한다 (앱 없이 점검·자동화용).
//!
//! 사용법:
//!   vaulttasks-cli list <볼트 폴더>... [--json] [--filter <전역 필터>] [--all]
//!   vaulttasks-cli alerts <볼트 폴더>... [--now "2026-12-20 09:00"]

use chrono::{Local, NaiveDateTime};
use vaulttasks_core::{ReminderSettings, ScanOptions, Scanner, VaultSpec, remind};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else { usage() };
    let mut vaults = Vec::new();
    let mut json = false;
    let mut all = false;
    let mut filter = None;
    let mut now = None;
    let mut it = args.into_iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--all" => all = true,
            "--filter" => filter = it.next(),
            "--now" => now = it.next(),
            "-h" | "--help" => usage(),
            _ => vaults.push(VaultSpec::new(a)),
        }
    }
    if vaults.is_empty() {
        usage();
    }
    let opts = ScanOptions { global_filter: filter, exclude: Vec::new() };
    let r = Scanner::new().scan(&vaults, &opts);
    for e in &r.errors {
        eprintln!("경고: {e}");
    }
    match cmd.as_str() {
        "list" => {
            let tasks: Vec<_> = r.tasks.iter().filter(|t| all || t.state.is_active()).collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&tasks).unwrap());
                return;
            }
            for t in &tasks {
                let due = match (t.due, t.due_time) {
                    (Some(d), Some(tm)) => format!("{d} {}", tm.format("%H:%M")),
                    (Some(d), None) => d.to_string(),
                    _ => "-".into(),
                };
                println!("[{}] {:<16} {}  ({}:{})", t.status, due, t.text, t.path, t.line + 1);
            }
            eprintln!("{}개 파일, 할 일 {}개, {} ms", r.files, tasks.len(), r.millis);
        }
        "alerts" => {
            let now = match now {
                Some(s) => NaiveDateTime::parse_from_str(&s, "%Y-%m-%d %H:%M").unwrap_or_else(|_| usage()),
                None => Local::now().naive_local(),
            };
            let alerts = remind::pending(&r.tasks, now, &ReminderSettings::default(), |_| false);
            for a in &alerts {
                let (title, body) = remind::message(a, "ko");
                println!("{title} | {}", body.replace('\n', " | "));
            }
            eprintln!("알림 {}개 (기준 {now})", alerts.len());
        }
        _ => usage(),
    }
}

fn usage() -> ! {
    eprintln!("사용법:\n  vaulttasks-cli list <볼트 폴더>... [--json] [--filter <전역 필터>] [--all]\n  vaulttasks-cli alerts <볼트 폴더>... [--now \"YYYY-MM-DD HH:MM\"]");
    std::process::exit(2)
}
