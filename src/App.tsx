import { listen } from "@tauri-apps/api/event";
import { LogicalSize, getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { AddTask } from "./components/AddTask";
import { AlertBanner } from "./components/AlertBanner";
import { Header } from "./components/Header";
import { Onboarding } from "./components/Onboarding";
import { ResizeHandles } from "./components/ResizeHandles";
import { SearchBar } from "./components/SearchBar";
import { SettingsView } from "./components/SettingsView";
import { Tabs } from "./components/Tabs";
import { TaskList } from "./components/TaskList";
import { Toasts } from "./components/Toasts";
import { chime } from "./lib/chime";
import { todayStr } from "./lib/dates";
import { buildGroups } from "./lib/groups";
import { useStore } from "./store";
import type { Alert, Settings, Tab } from "./types";

const COLLAPSED_H = 46;
const HEIGHT_KEY = "vaulttasks.expandedHeight";

function useSystemDark() {
  const [dark, setDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const on = () => setDark(mq.matches);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);
  return dark;
}

/** 테마·투명도·강조색·글자 크기를 문서에 반영한다. */
function useAppearance(settings: Settings | null) {
  const dark = useSystemDark();
  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    const theme = settings.theme === "system" ? (dark ? "dark" : "light") : settings.theme;
    root.dataset.theme = theme;
    root.style.setProperty("--alpha", String(Math.min(100, Math.max(20, settings.opacity)) / 100));
    if (settings.accent) root.style.setProperty("--accent", settings.accent);
    else root.style.removeProperty("--accent");
    root.style.fontSize = `${(14 * settings.fontScale) / 100}px`;
    root.lang = useStore.getState().lang;
  }, [settings, dark]);
}

export default function App() {
  const settings = useStore((s) => s.settings);
  const snapshot = useStore((s) => s.snapshot);
  const view = useStore((s) => s.view);
  const adding = useStore((s) => s.adding);
  const searching = useStore((s) => s.searching);
  const collapsed = useStore((s) => s.collapsed);
  const loadError = useStore((s) => s.loadError);
  const query = useStore((s) => s.query);

  useAppearance(settings);

  useEffect(() => {
    const st = useStore.getState();
    void st.init();
    const offs = [
      listen<number>("tasks-changed", () => void useStore.getState().reloadSnapshot()),
      listen<Alert[]>("reminder", (e) => {
        const s = useStore.getState();
        s.pushAlerts(e.payload);
        if (s.settings?.sound) chime();
        if (s.collapsed) void toggleCollapse(false);
      }),
      listen("open-settings", () => {
        const s = useStore.getState();
        if (s.collapsed) void toggleCollapse(false);
        s.setView("settings");
      }),
      listen("open-add", () => {
        const s = useStore.getState();
        if (s.collapsed) void toggleCollapse(false);
        s.setAdding(true);
      }),
      listen<Settings>("settings-changed", (e) => useStore.setState({ settings: e.payload })),
    ];
    // 앱을 접힌 채로 껐다가 접히지 않은 상태로 켜는 경우 창 높이를 되돌린다.
    void (async () => {
      const w = getCurrentWindow();
      const size = (await w.innerSize()).toLogical(await w.scaleFactor());
      const collapsed = useStore.getState().collapsed;
      if (!collapsed && size.height < 120) {
        const h = Number(localStorage.getItem(HEIGHT_KEY)) || 560;
        await w.setSize(new LogicalSize(size.width, h));
      } else if (collapsed && size.height > COLLAPSED_H + 20) {
        localStorage.setItem(HEIGHT_KEY, String(Math.round(size.height)));
        await w.setSize(new LogicalSize(size.width, COLLAPSED_H + 2));
      }
    })();
    const onKey = (e: KeyboardEvent) => {
      const s = useStore.getState();
      const typing = (e.target as HTMLElement).closest("input,textarea,select");
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
        e.preventDefault();
        s.setAdding(true);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        s.setView("list");
        s.setSearching(true);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r") {
        e.preventDefault();
        void s.refresh();
      } else if (e.key === "Escape" && !typing && !e.defaultPrevented) {
        if (s.view === "settings") s.setView("list");
        else if (s.alerts.length) s.dismissAlerts();
        else void api.hideWindow();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      offs.forEach((p) => void p.then((off) => off()));
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const onToggleCollapse = useCallback(() => void toggleCollapse(!useStore.getState().collapsed), []);

  const today = todayStr();
  const tabCounts = useMemo(() => {
    const c: Record<Tab, number> = { today: 0, upcoming: 0, all: 0, nodate: 0 };
    if (!snapshot || !settings) return c;
    for (const tab of Object.keys(c) as Tab[]) {
      c[tab] = buildGroups(snapshot.tasks, tab, query, settings, today)
        .filter((g) => g.id !== "doneToday")
        .reduce((n, g) => n + g.tasks.length, 0);
    }
    return c;
  }, [snapshot, settings, query, today]);

  const noVaults = settings && settings.vaults.length === 0;

  return (
    <div className="h-full p-[1px]">
      <div
        className={`glass relative flex h-full flex-col overflow-hidden rounded-[12px] border border-line-strong text-fg ${
          settings && settings.opacity < 55 ? "see-through" : ""
        }`}
      >
        <Header onToggleCollapse={onToggleCollapse} />
        {!collapsed && (
          <>
            {loadError && <div className="mx-3 mb-2 rounded bg-bad/15 px-2 py-1 text-[0.8rem] text-bad">{loadError}</div>}
            {view === "settings" ? (
              <SettingsView />
            ) : noVaults ? (
              <Onboarding />
            ) : (
              <>
                <AlertBanner />
                {adding && <AddTask />}
                {searching && <SearchBar />}
                <Tabs counts={tabCounts} />
                <TaskList />
              </>
            )}
          </>
        )}
        <Toasts />
        <ResizeHandles vertical={!collapsed} />
      </div>
    </div>
  );
}

/** 창을 머리줄 높이로 접거나 원래 높이로 펼친다. */
async function toggleCollapse(collapse: boolean) {
  const w = getCurrentWindow();
  const size = (await w.innerSize()).toLogical(await w.scaleFactor());
  if (collapse) {
    if (size.height > COLLAPSED_H + 20) localStorage.setItem(HEIGHT_KEY, String(Math.round(size.height)));
    useStore.getState().setCollapsed(true);
    await w.setSize(new LogicalSize(size.width, COLLAPSED_H + 2));
  } else {
    const h = Number(localStorage.getItem(HEIGHT_KEY)) || 560;
    useStore.getState().setCollapsed(false);
    await w.setSize(new LogicalSize(size.width, h));
  }
}
