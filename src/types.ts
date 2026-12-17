export type TaskState = "open" | "inProgress" | "done" | "cancelled";
export type Priority = "lowest" | "low" | "normal" | "medium" | "high" | "highest";
export type FieldStyle = "emoji" | "dataview";

export interface Task {
  id: string;
  key: string;
  vault: number;
  path: string;
  line: number;
  raw: string;
  status: string;
  state: TaskState;
  text: string;
  tags: string[];
  due: string | null;
  dueTime: string | null;
  scheduled: string | null;
  start: string | null;
  created: string | null;
  done: string | null;
  cancelled: string | null;
  priority: Priority;
  recurrence: string | null;
  heading: string | null;
  style: FieldStyle;
  depth: number;
}

export interface VaultStatus {
  name: string;
  root: string;
  ok: boolean;
}

export interface Snapshot {
  tasks: Task[];
  vaults: VaultStatus[];
  files: number;
  errors: string[];
  scannedAt: string;
  millis: number;
  seq: number;
}

export interface ReminderSettings {
  enabled: boolean;
  daysBefore: number[];
  atTime: string;
  minutesBefore: number[];
  overdueDaily: boolean;
  catchUpHours: number;
}

export interface WriteOptions {
  stampDone: boolean;
  defaultStyle: FieldStyle;
}

export type ThemeName = "system" | "light" | "dark" | "midnight" | "aurora" | "paper" | "forest";
export type WindowLevel = "normal" | "top" | "bottom";

export interface Settings {
  language: "system" | "ko" | "en";
  vaults: string[];
  exclude: string[];
  globalFilter: string;
  inboxVault: number;
  inboxPath: string;
  write: WriteOptions;
  addCreatedDate: boolean;
  reminders: ReminderSettings;
  sound: boolean;
  theme: ThemeName;
  accent: string;
  opacity: number;
  fontScale: number;
  compact: boolean;
  showPath: boolean;
  showDoneToday: boolean;
  upcomingDays: number;
  windowLevel: WindowLevel;
  skipTaskbar: boolean;
  autostart: boolean;
  closeToTray: boolean;
}

export interface NewTask {
  text: string;
  due: string | null;
  dueTime: string | null;
  priority: Priority;
  created: string | null;
}

export type AlertKind =
  | { type: "daysBefore"; days: number }
  | { type: "minutesBefore"; minutes: number }
  | { type: "overdue"; days: number };

export interface Alert {
  key: string;
  taskId: string;
  text: string;
  due: string;
  dueTime: string | null;
  kind: AlertKind;
  at: string;
}

export type RecurrenceOutcome = "none" | "created" | "unsupported";

export interface AppInfo {
  version: string;
  os: string;
  settingsPath: string;
}

export type Tab = "today" | "upcoming" | "all" | "nodate";

export interface ThirdPartyPackage {
  name: string;
  version: string;
  license: string;
  ecosystem: "npm" | "cargo";
  repository?: string;
  author?: string;
  text?: number;
}

export interface ThirdPartyNotices {
  generatedAt: string;
  packages: ThirdPartyPackage[];
  texts: string[];
}
