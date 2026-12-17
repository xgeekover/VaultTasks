import { CornerDownLeft, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { addDays, todayStr } from "../lib/dates";
import { TimeInput, normalizeTime } from "../lib/timeInput";
import { useStore } from "../store";
import type { Priority } from "../types";
import { IconButton } from "./ui";

const PRIOS: Priority[] = ["highest", "high", "medium", "normal", "low", "lowest"];

/** 설정에 적힌 경로 틀을 미리 보여 준다(실제 계산은 Rust가 한다). */
function previewPath(tpl: string): string {
  const d = todayStr();
  const [y, m, dd] = d.split("-");
  let p = tpl.split("{{date}}").join(d).split("{{YYYY}}").join(y).split("{{MM}}").join(m).split("{{DD}}").join(dd);
  if (!/\.md$/i.test(p)) p += ".md";
  return p;
}

export function AddTask() {
  const t = useStore((s) => s.t);
  const settings = useStore((s) => s.settings);
  const addTask = useStore((s) => s.addTask);
  const setAdding = useStore((s) => s.setAdding);
  const [text, setText] = useState("");
  const [due, setDue] = useState(todayStr());
  const [time, setTime] = useState("");
  const [priority, setPriority] = useState<Priority>("normal");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => input.current?.focus(), []);

  const submit = async () => {
    const body = text.trim();
    if (!body || busy) return;
    if (time.trim() && !normalizeTime(time)) return;
    setBusy(true);
    const ok = await addTask({
      text: body,
      due: due || null,
      dueTime: due ? normalizeTime(time) : null,
      priority,
      created: settings?.addCreatedDate ? todayStr() : null,
    });
    setBusy(false);
    if (ok) {
      setText("");
      setTime("");
      input.current?.focus();
    }
  };

  const today = todayStr();
  return (
    <div className="fade-in mx-2 mb-2 rounded-lg border border-line bg-sunken p-2">
      <div className="flex items-center gap-1">
        <input
          ref={input}
          className="field min-w-0 flex-1 !border-transparent !bg-transparent !px-1 text-[0.95rem]"
          placeholder={t("add.placeholder")}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing) void submit();
            if (e.key === "Escape") setAdding(false);
          }}
        />
        <IconButton title={t("btn.add")} onClick={() => void submit()} disabled={!text.trim() || busy}>
          <CornerDownLeft size={15} />
        </IconButton>
        <IconButton title={t("btn.close")} onClick={() => setAdding(false)}>
          <X size={15} />
        </IconButton>
      </div>
      <div className="mt-1.5 flex flex-wrap items-center gap-1 text-[0.78rem]">
        {[
          { label: t("task.today"), v: today },
          { label: t("task.tomorrow"), v: addDays(today, 1) },
          { label: "—", v: "" },
        ].map((o) => (
          <button
            key={o.label}
            type="button"
            onClick={() => setDue(o.v)}
            className={`h-6 rounded px-1.5 ${due === o.v ? "bg-active text-accent" : "text-fg-2 hover:bg-hover"}`}
          >
            {o.label}
          </button>
        ))}
        <input type="date" aria-label={t("add.due")} className="field h-6 !py-0 text-[0.78rem]" value={due} onChange={(e) => setDue(e.target.value)} />
        <TimeInput label={t("add.time")} className="h-6 !py-0 text-[0.78rem]" value={time} disabled={!due} onChange={setTime} />
        <select
          aria-label={t("add.priority")}
          className="field h-6 appearance-none !py-0 text-[0.78rem]"
          value={priority}
          onChange={(e) => setPriority(e.target.value as Priority)}
        >
          {PRIOS.map((p) => (
            <option key={p} value={p}>
              {t(`prio.${p}`)}
            </option>
          ))}
        </select>
      </div>
      {settings && (
        <div className="mt-1 truncate px-1 text-[0.72rem] text-fg-3">
          {t("add.to", { path: previewPath(settings.inboxPath) })}
        </div>
      )}
    </div>
  );
}
