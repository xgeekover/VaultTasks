import { useStore } from "../store";
import type { Tab } from "../types";
import { cx } from "./ui";

const TABS: Tab[] = ["today", "upcoming", "all", "nodate"];

export function Tabs({ counts }: { counts: Record<Tab, number> }) {
  const t = useStore((s) => s.t);
  const tab = useStore((s) => s.tab);
  const setTab = useStore((s) => s.setTab);
  return (
    <div role="tablist" className="flex shrink-0 gap-0.5 px-2 pb-1.5">
      {TABS.map((id) => (
        <button
          key={id}
          type="button"
          role="tab"
          aria-selected={tab === id}
          onClick={() => setTab(id)}
          className={cx(
            "flex h-7 flex-1 items-center justify-center gap-1 rounded-md text-[0.8rem] font-medium transition-colors",
            tab === id ? "bg-active text-fg" : "text-fg-3 hover:bg-hover hover:text-fg-2",
          )}
        >
          {t(`tab.${id}`)}
          {counts[id] > 0 && <span className={cx("tabular-nums", tab === id ? "text-accent" : "text-fg-3")}>{counts[id]}</span>}
        </button>
      ))}
    </div>
  );
}
