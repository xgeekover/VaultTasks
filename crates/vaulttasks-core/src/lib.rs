//! VaultTasks 엔진: Obsidian 볼트의 할 일을 읽고, 안전하게 고치고, 마감 알림 시각을 계산한다.
//! 화면(Tauri)과 명령줄 도구가 함께 쓴다. 네트워크를 쓰지 않는다.

pub mod edit;
pub mod model;
pub mod obsidian;
pub mod parse;
pub mod recur;
pub mod remind;
pub mod scan;
pub mod util;

pub use edit::{EditError, NewTask, RecurrenceOutcome, WriteOptions};
pub use model::{FieldStyle, Priority, Task, TaskState};
pub use remind::{Alert, AlertKind, ReminderSettings};
pub use scan::{ScanOptions, ScanResult, Scanner, VaultSpec};
