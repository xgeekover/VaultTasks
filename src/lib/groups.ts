import type { Settings, Tab, Task } from "../types";
import { addDays, daysToWeekEnd, diffDays, dueMillis } from "./dates";
import { plainText } from "./md";

export type GroupId = "overdue" | "today" | "tomorrow" | "week" | "later" | "none" | "doneToday";

export interface Group {
  id: GroupId;
  tasks: Task[];
}

const PRIO_RANK: Record<Task["priority"], number> = {
  highest: 0,
  high: 1,
  medium: 2,
  normal: 3,
  low: 4,
  lowest: 5,
};

export const isActive = (t: Task) => t.state === "open" || t.state === "inProgress";

/** 할 일이 화면에서 기준으로 삼는 날짜: 마감, 없으면 예정일 */
export function anchor(t: Task): string | null {
  return t.due ?? t.scheduled ?? null;
}

function compare(a: Task, b: Task): number {
  const da = anchor(a);
  const db = anchor(b);
  if (da && db) {
    const d = dueMillis(da, a.dueTime) - dueMillis(db, b.dueTime);
    if (d !== 0) return d;
  } else if (da || db) {
    return da ? -1 : 1;
  }
  const p = PRIO_RANK[a.priority] - PRIO_RANK[b.priority];
  if (p !== 0) return p;
  if (a.path !== b.path) return a.path.localeCompare(b.path);
  return a.line - b.line;
}

export function bucket(t: Task, today: string): GroupId {
  const a = anchor(t);
  if (!a) return "none";
  const d = diffDays(today, a);
  if (d < 0) return "overdue";
  if (d === 0) return "today";
  if (d === 1) return "tomorrow";
  return d <= daysToWeekEnd(today) ? "week" : "later";
}

/** "#태그"는 태그로, 나머지는 본문·파일 경로·제목에서 찾는다. 모든 단어가 맞아야 한다. */
export function matches(t: Task, query: string): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const hay = `${plainText(t.text)} ${t.path} ${t.heading ?? ""}`.toLowerCase();
  const tags = t.tags.map((x) => x.toLowerCase());
  return words.every((w) => {
    if (w.startsWith("#") && w.length > 1) return tags.some((tg) => tg === w || tg.startsWith(`${w}/`));
    return hay.includes(w) || tags.some((tg) => tg.includes(w));
  });
}

export function buildGroups(tasks: Task[], tab: Tab, query: string, settings: Settings, today: string): Group[] {
  const filtered = tasks.filter((t) => matches(t, query));
  const active = filtered.filter(isActive);
  const map = new Map<GroupId, Task[]>();
  const push = (id: GroupId, t: Task) => {
    const arr = map.get(id);
    if (arr) arr.push(t);
    else map.set(id, [t]);
  };
  const limit = addDays(today, Math.max(1, settings.upcomingDays));

  for (const t of active) {
    const b = bucket(t, today);
    switch (tab) {
      case "today":
        if (b === "overdue" || b === "today") push(b, t);
        break;
      case "upcoming": {
        const a = anchor(t);
        if (a && a > today && a <= limit) push(b, t);
        break;
      }
      case "all":
        push(b, t);
        break;
      case "nodate":
        if (b === "none") push(b, t);
        break;
    }
  }

  if (settings.showDoneToday && (tab === "today" || tab === "all")) {
    for (const t of filtered) if (t.state === "done" && t.done === today) push("doneToday", t);
  }

  const order: GroupId[] = ["overdue", "today", "tomorrow", "week", "later", "none", "doneToday"];
  return order
    .filter((id) => map.has(id))
    .map((id) => ({ id, tasks: map.get(id)!.sort(compare) }));
}

export function counts(tasks: Task[], today: string) {
  let overdue = 0;
  let todayN = 0;
  for (const t of tasks) {
    if (!isActive(t)) continue;
    const a = anchor(t);
    if (!a) continue;
    if (a < today) overdue++;
    else if (a === today) todayN++;
  }
  return { overdue, today: todayN };
}
