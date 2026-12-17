import { CalendarClock, Check, ExternalLink, Pencil, Repeat } from "lucide-react";
import { memo, useEffect, useRef, useState } from "react";
import { api, errText } from "../api";
import { addDays, diffDays, fmtTime, nextMonday, shortDate, todayStr } from "../lib/dates";
import { anchor } from "../lib/groups";
import { renderInline } from "../lib/md";
import { TimeInput, normalizeTime } from "../lib/timeInput";
import { useStore } from "../store";
import type { Priority, Task } from "../types";
import { Button, cx } from "./ui";

const PRIO_COLOR: Record<Task["priority"], string> = {
  highest: "var(--bad)",
  high: "var(--warn)",
  medium: "var(--accent)",
  normal: "rgb(var(--fg-rgb) / 0.45)",
  low: "rgb(var(--fg-rgb) / 0.3)",
  lowest: "rgb(var(--fg-rgb) / 0.2)",
};

function DueChip({ task }: { task: Task }) {
  const t = useStore((s) => s.t);
  const lang = useStore((s) => s.lang);
  const a = anchor(task);
  if (!a) return null;
  const today = todayStr();
  const d = diffDays(today, a);
  const done = task.state === "done" || task.state === "cancelled";
  let label: string;
  if (d < -1) label = t("due.overdue", { n: -d });
  else if (d === -1) label = t("due.yesterday");
  else if (d === 0) label = t("due.today");
  else if (d === 1) label = t("due.tomorrow");
  else if (d < 7) label = shortDate(a, lang);
  else label = shortDate(a, lang);
  const tone = done ? "text-fg-3" : d < 0 ? "text-bad" : d === 0 ? "text-warn" : "text-fg-2";
  return (
    <span className={cx("inline-flex items-center gap-1 tabular-nums", tone)} title={a}>
      {!task.due && task.scheduled ? "⏳ " : ""}
      {label}
      {task.dueTime && <span>{fmtTime(task.dueTime, lang)}</span>}
    </span>
  );
}

function PostponeMenu({ task, onClose }: { task: Task; onClose: () => void }) {
  const t = useStore((s) => s.t);
  const setDue = useStore((s) => s.setDue);
  const ref = useRef<HTMLDivElement>(null);
  const today = todayStr();
  const [date, setDate] = useState(task.due ?? today);
  const [time, setTime] = useState(task.dueTime ?? "");

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      const el = e.target as HTMLElement;
      if (ref.current && !ref.current.contains(el) && !el.closest?.("[data-menu-toggle]")) onClose();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const go = (d: string | null, tm: string | null = task.dueTime) => {
    onClose();
    void setDue(task, d, d ? tm : null);
  };
  const base = task.due && task.due > today ? task.due : today;

  return (
    <div
      ref={ref}
      className="fade-in absolute right-1 top-full z-30 mt-1 w-64 rounded-lg border border-line-strong bg-popover p-1.5 shadow-xl"
    >
      <div className="grid grid-cols-2 gap-1">
        <Button variant="ghost" className="justify-start" onClick={() => go(today)}>
          {t("task.today")}
        </Button>
        <Button variant="ghost" className="justify-start" onClick={() => go(addDays(today, 1))}>
          {t("task.tomorrow")}
        </Button>
        <Button variant="ghost" className="justify-start" onClick={() => go(nextMonday(today))}>
          {t("task.nextWeek")}
        </Button>
        <Button variant="ghost" className="justify-start" onClick={() => go(addDays(base, 7))}>
          {t("task.plus7")}
        </Button>
      </div>
      <div className="my-1.5 h-px bg-line" />
      <div className="px-1 pb-1 text-[0.75rem] text-fg-3">{t("task.pick")}</div>
      <div className="flex gap-1 px-1">
        <input type="date" className="field min-w-0 flex-1" value={date} onChange={(e) => setDate(e.target.value)} />
        <TimeInput label={t("add.time")} className="shrink-0" value={time} onChange={setTime} />
      </div>
      <div className="mt-1.5 flex justify-between px-1">
        {task.due ? (
          <Button variant="danger" onClick={() => go(null)}>
            {t("task.removeDue")}
          </Button>
        ) : (
          <span />
        )}
        <Button variant="primary" disabled={!date || (time.trim() !== "" && !normalizeTime(time))} onClick={() => go(date, normalizeTime(time))}>
          {t("task.apply")}
        </Button>
      </div>
    </div>
  );
}

const PRIOS: Priority[] = ["highest", "high", "medium", "normal", "low", "lowest"];

/** 글·우선순위 고치기와 삭제. 삭제는 한 번 더 묻는다. */
function EditMenu({ task, onClose }: { task: Task; onClose: () => void }) {
  const t = useStore((s) => s.t);
  const updateTask = useStore((s) => s.updateTask);
  const deleteTask = useStore((s) => s.deleteTask);
  const ref = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [text, setText] = useState(task.text);
  const [priority, setPriority] = useState<Priority>(task.priority);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
    const onDown = (e: MouseEvent) => {
      const el = e.target as HTMLElement;
      if (ref.current && !ref.current.contains(el) && !el.closest?.("[data-menu-toggle]")) onClose();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const changedText = text.trim() !== task.text.trim();
  const changedPrio = priority !== task.priority;
  const canSave = text.trim() !== "" && (changedText || changedPrio) && !busy;

  const save = async () => {
    if (!canSave) return;
    setBusy(true);
    const ok = await updateTask(task, changedText ? text.trim() : null, changedPrio ? priority : null);
    setBusy(false);
    if (ok) onClose();
  };
  const remove = async () => {
    setBusy(true);
    const ok = await deleteTask(task);
    setBusy(false);
    if (ok) onClose();
  };

  return (
    <div
      ref={ref}
      className="fade-in absolute left-1 right-1 top-full z-30 mt-1 rounded-lg border border-line-strong bg-popover p-2 shadow-xl"
    >
      {asking ? (
        <>
          <div className="px-1 pb-2 text-[0.82rem] leading-snug text-fg-2">{t("task.deleteAsk")}</div>
          <div className="flex justify-end gap-1">
            <Button onClick={() => setAsking(false)} disabled={busy}>
              {t("task.cancel")}
            </Button>
            <Button variant="primary" className="!bg-bad" onClick={() => void remove()} disabled={busy}>
              {t("task.deleteYes")}
            </Button>
          </div>
        </>
      ) : (
        <>
          <input
            ref={inputRef}
            aria-label={t("task.text")}
            className="field w-full"
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                e.preventDefault();
                void save();
              }
            }}
          />
          <div className="mt-1.5 flex items-center gap-1.5">
            <select
              aria-label={t("add.priority")}
              className="field h-7 appearance-none !py-0 text-[0.8rem]"
              value={priority}
              onChange={(e) => setPriority(e.target.value as Priority)}
            >
              {PRIOS.map((p) => (
                <option key={p} value={p}>
                  {t(`prio.${p}`)}
                </option>
              ))}
            </select>
            <span className="min-w-0 flex-1 truncate text-[0.7rem] text-fg-3" title={t("task.editHint")}>
              {t("task.editHint")}
            </span>
          </div>
          <div className="mt-2 flex items-center justify-between">
            <Button variant="danger" onClick={() => setAsking(true)} disabled={busy}>
              {t("task.delete")}
            </Button>
            <div className="flex gap-1">
              <Button variant="ghost" onClick={onClose} disabled={busy}>
                {t("task.cancel")}
              </Button>
              <Button variant="primary" onClick={() => void save()} disabled={!canSave}>
                {t("task.save")}
              </Button>
            </div>
          </div>
        </>
      )}
    </div>
  );
}

export const TaskItem = memo(function TaskItem({ task, showVault }: { task: Task; showVault: boolean }) {
  const t = useStore((s) => s.t);
  const settings = useStore((s) => s.settings);
  const pending = useStore((s) => s.pending[task.id]);
  const highlight = useStore((s) => s.highlight === task.id);
  const vaultName = useStore((s) => s.snapshot?.vaults[task.vault]?.name);
  const toggle = useStore((s) => s.toggle);
  const toast = useStore((s) => s.toast);
  const [menu, setMenu] = useState(false);
  const [editing, setEditing] = useState(false);
  const rowRef = useRef<HTMLDivElement>(null);

  const doneNow = pending ?? (task.state === "done" || task.state === "cancelled");
  const compact = settings?.compact;
  const file = task.path.replace(/\.md$/i, "").split("/").pop();

  useEffect(() => {
    if (highlight) rowRef.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [highlight]);

  const open = () => api.openTask(task.id).catch((e) => toast(t("toast.error", { e: errText(e) }), "error"));

  return (
    <div
      ref={rowRef}
      className={cx(
        "group relative flex items-start gap-2 rounded-md px-2 transition-colors hover:bg-hover",
        compact ? "py-1" : "py-1.5",
        highlight && "alerting",
      )}
      style={{ paddingLeft: `${0.5 + Math.min(task.depth, 3) * 0.9}rem` }}
    >
      <button
        type="button"
        role="checkbox"
        aria-checked={doneNow}
        aria-label={task.text}
        onClick={() => void toggle(task)}
        className={cx(
          "mt-[3px] flex size-[17px] shrink-0 items-center justify-center rounded-full border-[1.6px] transition-all",
          doneNow ? "border-transparent bg-accent text-white" : "hover:scale-110",
        )}
        style={doneNow ? undefined : { borderColor: PRIO_COLOR[task.priority] }}
      >
        {doneNow && <Check size={11} strokeWidth={3} />}
        {!doneNow && task.state === "inProgress" && <span className="size-[7px] rounded-full bg-accent" title={t("task.inProgress")} />}
      </button>
      <div className="min-w-0 flex-1">
        <div
          className={cx("break-words text-[0.92rem] leading-snug", doneNow && "strike text-fg-3")}
          title={task.raw.trim()}
          onDoubleClick={() => {
            setMenu(false);
            setEditing(true);
          }}
        >
          {renderInline(task.text)}
        </div>
        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 text-[0.74rem] text-fg-3">
          <DueChip task={task} />
          {task.recurrence && (
            <span className="inline-flex items-center gap-0.5" title={task.recurrence}>
              <Repeat size={11} />
            </span>
          )}
          {settings?.showPath && (
            <button type="button" onClick={open} className="max-w-[11rem] truncate hover:text-fg-2 hover:underline" title={task.path}>
              {showVault && vaultName ? `${vaultName} › ` : ""}
              {file}
            </button>
          )}
        </div>
      </div>
      <div className={cx("flex shrink-0 gap-0.5 opacity-0 transition-opacity group-hover:opacity-100", (menu || editing) && "opacity-100")}>
        <button
          type="button"
          data-menu-toggle
          title={t("task.edit")}
          aria-label={t("task.edit")}
          onClick={() => {
            setMenu(false);
            setEditing((v) => !v);
          }}
          className="flex size-6 items-center justify-center rounded text-fg-3 hover:bg-active hover:text-fg"
        >
          <Pencil size={13} />
        </button>
        {!doneNow && (
          <button
            type="button"
            data-menu-toggle
            title={t("task.postpone")}
            aria-label={t("task.postpone")}
            onClick={() => {
              setEditing(false);
              setMenu((v) => !v);
            }}
            className="flex size-6 items-center justify-center rounded text-fg-3 hover:bg-active hover:text-fg"
          >
            <CalendarClock size={14} />
          </button>
        )}
        <button
          type="button"
          title={t("task.open")}
          aria-label={t("task.open")}
          onClick={open}
          className="flex size-6 items-center justify-center rounded text-fg-3 hover:bg-active hover:text-fg"
        >
          <ExternalLink size={13} />
        </button>
      </div>
      {menu && <PostponeMenu task={task} onClose={() => setMenu(false)} />}
      {editing && <EditMenu task={task} onClose={() => setEditing(false)} />}
    </div>
  );
});
