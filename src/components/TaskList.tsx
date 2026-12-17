import { useMemo } from "react";
import { todayStr } from "../lib/dates";
import { buildGroups, type GroupId } from "../lib/groups";
import { useStore } from "../store";
import { TaskItem } from "./TaskItem";
import { cx } from "./ui";

const GROUP_TONE: Partial<Record<GroupId, string>> = { overdue: "text-bad", today: "text-warn" };

export function TaskList() {
  const t = useStore((s) => s.t);
  const snapshot = useStore((s) => s.snapshot);
  const settings = useStore((s) => s.settings);
  const tab = useStore((s) => s.tab);
  const query = useStore((s) => s.query);
  const today = todayStr();

  const groups = useMemo(
    () => (snapshot && settings ? buildGroups(snapshot.tasks, tab, query, settings, today) : []),
    [snapshot, settings, tab, query, today],
  );
  const showVault = (snapshot?.vaults.length ?? 0) > 1;

  if (!snapshot) return <div className="flex-1" />;

  if (groups.length === 0) {
    const key = query ? "empty.search" : (`empty.${tab}` as const);
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center text-fg-3">
        <div className="text-3xl opacity-60">✓</div>
        <div className="text-[0.9rem]">{t(key, { n: settings?.upcomingDays ?? 7 })}</div>
      </div>
    );
  }

  return (
    <div className="scroll min-h-0 flex-1 overflow-y-auto px-1.5 pb-2">
      {groups.map((g) => (
        <section key={g.id} className="mb-1">
          <h3
            className={cx(
              "sticky top-0 z-10 flex items-center gap-1.5 px-2 pb-0.5 pt-2 text-[0.72rem] font-semibold uppercase tracking-wide backdrop-blur-[2px]",
              GROUP_TONE[g.id] ?? "text-fg-3",
            )}
          >
            {t(`group.${g.id}`)}
            <span className="font-normal tabular-nums text-fg-3">{g.tasks.length}</span>
          </h3>
          {g.tasks.map((task) => (
            <TaskItem key={task.id} task={task} showVault={showVault} />
          ))}
        </section>
      ))}
    </div>
  );
}
