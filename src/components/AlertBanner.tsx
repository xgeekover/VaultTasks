import { BellRing } from "lucide-react";
import { dueMillis, fmtTime, shortDate } from "../lib/dates";
import { plainText } from "../lib/md";
import { useStore } from "../store";
import type { Alert } from "../types";
import { Button } from "./ui";

function kindLabel(a: Alert, t: ReturnType<typeof useStore.getState>["t"]): string {
  if (a.kind.type !== "overdue" && a.dueTime && dueMillis(a.due, a.dueTime) < Date.now()) return t("due.passed");
  switch (a.kind.type) {
    case "overdue":
      return t("due.overdue", { n: a.kind.days });
    case "daysBefore":
      return a.kind.days === 0 ? t("due.today") : a.kind.days === 1 ? t("due.tomorrow") : t("due.inDays", { n: a.kind.days });
    case "minutesBefore":
      return a.kind.minutes === 0 ? t("due.now") : t("due.inMinutes", { n: a.kind.minutes });
  }
}

export function AlertBanner() {
  const t = useStore((s) => s.t);
  const lang = useStore((s) => s.lang);
  const alerts = useStore((s) => s.alerts);
  const dismiss = useStore((s) => s.dismissAlerts);
  const setHighlight = useStore((s) => s.setHighlight);
  if (alerts.length === 0) return null;
  return (
    <div role="alert" className="fade-in alerting mx-2 mb-2 rounded-lg border border-warn/50 bg-warn/12 p-2">
      <div className="mb-1 flex items-center gap-1.5 text-[0.8rem] font-semibold text-warn">
        <BellRing size={14} />
        {t("alert.title")}
        <span className="flex-1" />
        <Button variant="ghost" className="!h-6 !px-2 text-fg" onClick={dismiss}>
          {t("alert.dismiss")}
        </Button>
      </div>
      <ul className="space-y-0.5">
        {alerts.map((a) => (
          <li key={a.key}>
            <button
              type="button"
              className="flex w-full items-baseline gap-2 rounded px-1 text-left text-[0.85rem] hover:bg-hover"
              onClick={() => setHighlight(a.taskId)}
            >
              <span className="min-w-0 flex-1 truncate">{plainText(a.text)}</span>
              <span className="shrink-0 text-[0.75rem] text-fg-2">
                {kindLabel(a, t)} · {shortDate(a.due, lang)}
                {a.dueTime ? ` ${fmtTime(a.dueTime, lang)}` : ""}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
