import { getCurrentWindow } from "@tauri-apps/api/window";
import { ChevronDown, ChevronUp, EyeOff, Pin, Plus, Search, Settings as SettingsIcon } from "lucide-react";
import type { MouseEvent } from "react";
import { buildGroups, counts } from "../lib/groups";
import { plainText } from "../lib/md";
import { todayStr } from "../lib/dates";
import { useStore } from "../store";
import { IconButton, cx } from "./ui";
import { api } from "../api";

export function Header({ onToggleCollapse }: { onToggleCollapse: () => void }) {
  const t = useStore((s) => s.t);
  const snapshot = useStore((s) => s.snapshot);
  const settings = useStore((s) => s.settings);
  const view = useStore((s) => s.view);
  const adding = useStore((s) => s.adding);
  const searching = useStore((s) => s.searching);
  const collapsed = useStore((s) => s.collapsed);
  const { setAdding, setSearching, setView, saveSettings } = useStore.getState();

  const today = todayStr();
  const c = counts(snapshot?.tasks ?? [], today);
  // 접혔을 때 머리줄에 가장 급한 할 일 하나를 보여 준다.
  const next = collapsed && snapshot && settings ? buildGroups(snapshot.tasks, "all", "", settings, today)[0]?.tasks[0] : undefined;
  const pinned = settings?.windowLevel === "top";

  // 데코레이션 없는 창: 머리줄을 끌면 창이 움직이고, 두 번 누르면 접힌다.
  // 누르자마자 끌기를 시작하면 두 번 누르기가 묻히는 환경이 있어, 3px 이상 움직였을 때 끌기를 시작한다.
  const onMouseDown = (e: MouseEvent) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button,input,select,a")) return;
    if (e.detail === 2) {
      onToggleCollapse();
      return;
    }
    const x0 = e.screenX;
    const y0 = e.screenY;
    const move = (ev: globalThis.MouseEvent) => {
      if (Math.abs(ev.screenX - x0) + Math.abs(ev.screenY - y0) > 3) {
        stop();
        void getCurrentWindow().startDragging();
      }
    };
    const stop = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", stop);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", stop);
  };

  return (
    <header onMouseDown={onMouseDown} className="flex h-[46px] shrink-0 cursor-default select-none items-center gap-1.5 pl-3 pr-1.5">
      <img src="/logo.svg" alt="" className="size-5 shrink-0" draggable={false} />
      <div className="min-w-0 flex-1 truncate text-[0.88rem]">
        {c.overdue + c.today === 0 ? (
          <span className="text-fg-2">{t("header.allClear")}</span>
        ) : (
          <span className="flex items-center gap-2">
            {c.overdue > 0 && (
              <span className="inline-flex items-center gap-1 font-semibold text-bad">
                <span className="size-1.5 rounded-full bg-bad" />
                {t("header.overdue", { n: c.overdue })}
              </span>
            )}
            {c.today > 0 && (
              <span className="inline-flex items-center gap-1 font-semibold text-warn">
                <span className="size-1.5 rounded-full bg-warn" />
                {t("header.today", { n: c.today })}
              </span>
            )}
          </span>
        )}
      </div>
      {next && next.state !== "done" && (
        <div className="min-w-0 max-w-[45%] truncate text-[0.8rem] text-fg-2" title={plainText(next.text)}>
          {plainText(next.text)}
        </div>
      )}
      {!collapsed && (
        <>
          <IconButton title={t("btn.add")} active={adding} onClick={() => setAdding(!adding)}>
            <Plus size={16} />
          </IconButton>
          <IconButton
            title={t("btn.search")}
            active={searching}
            onClick={() => {
              setView("list");
              setSearching(!searching);
            }}
          >
            <Search size={15} />
          </IconButton>
          <IconButton
            title={t("btn.pin")}
            active={pinned}
            onClick={() => saveSettings({ windowLevel: pinned ? "normal" : "top" }, true)}
          >
            <Pin size={15} className={cx(!pinned && "rotate-45")} />
          </IconButton>
          <IconButton
            title={t("btn.settings")}
            active={view === "settings"}
            onClick={() => setView(view === "settings" ? "list" : "settings")}
          >
            <SettingsIcon size={15} />
          </IconButton>
        </>
      )}
      <IconButton title={t("btn.collapse")} onClick={onToggleCollapse}>
        {collapsed ? <ChevronDown size={16} /> : <ChevronUp size={16} />}
      </IconButton>
      <IconButton title={t("btn.hide")} onClick={() => void api.hideWindow()}>
        <EyeOff size={15} />
      </IconButton>
    </header>
  );
}
