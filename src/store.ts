import { create } from "zustand";
import { api, errText } from "./api";
import { resolveLang, translate, type I18nKey, type Lang } from "./i18n";
import type { Alert, NewTask, Priority, Settings, Snapshot, Tab, Task } from "./types";

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
}

interface State {
  settings: Settings | null;
  snapshot: Snapshot | null;
  lang: Lang;
  tab: Tab;
  query: string;
  searching: boolean;
  view: "list" | "settings";
  adding: boolean;
  collapsed: boolean;
  toasts: Toast[];
  /** 낙관적 완료 표시 (id → done) */
  pending: Record<string, boolean>;
  alerts: Alert[];
  highlight: string | null;
  loadError: string | null;

  t: (key: I18nKey, vars?: Record<string, string | number>) => string;
  init: () => Promise<void>;
  setSnapshot: (s: Snapshot) => void;
  reloadSnapshot: () => Promise<void>;
  refresh: () => Promise<void>;
  saveSettings: (patch: Partial<Settings>, quiet?: boolean) => Promise<void>;
  setTab: (tab: Tab) => void;
  setQuery: (q: string) => void;
  setSearching: (v: boolean) => void;
  setView: (v: "list" | "settings") => void;
  setAdding: (v: boolean) => void;
  setCollapsed: (v: boolean) => void;
  toast: (text: string, kind?: Toast["kind"]) => void;
  dismissToast: (id: number) => void;
  toggle: (task: Task) => Promise<void>;
  setDue: (task: Task, date: string | null, time: string | null) => Promise<void>;
  updateTask: (task: Task, text: string | null, priority: Priority | null) => Promise<boolean>;
  deleteTask: (task: Task) => Promise<boolean>;
  addTask: (task: NewTask) => Promise<boolean>;
  pushAlerts: (alerts: Alert[]) => void;
  dismissAlerts: () => void;
  setHighlight: (id: string | null) => void;
}

let toastSeq = 1;
const TAB_KEY = "vaulttasks.tab";
const COLLAPSED_KEY = "vaulttasks.collapsed";

function isConflict(e: string) {
  return e.includes("바뀌어") || e.toLowerCase().includes("changed");
}

export const useStore = create<State>((set, get) => ({
  settings: null,
  snapshot: null,
  lang: resolveLang("system"),
  tab: (localStorage.getItem(TAB_KEY) as Tab | null) ?? "today",
  query: "",
  searching: false,
  view: "list",
  adding: false,
  collapsed: localStorage.getItem(COLLAPSED_KEY) === "1",
  toasts: [],
  pending: {},
  alerts: [],
  highlight: null,
  loadError: null,

  t: (key, vars) => translate(get().lang, key, vars),

  init: async () => {
    try {
      const settings = await api.getSettings();
      const lang = resolveLang(settings.language);
      set({ settings, lang });
      void api.setUiLanguage(lang);
      const snapshot = await api.getSnapshot();
      set({ snapshot });
    } catch (e) {
      set({ loadError: errText(e) });
    }
  },

  setSnapshot: (snapshot) => {
    // 파일에 반영된 할 일은 낙관적 표시를 지운다.
    const pending = { ...get().pending };
    const byId = new Map(snapshot.tasks.map((t) => [t.id, t]));
    for (const id of Object.keys(pending)) if (!byId.has(id)) delete pending[id];
    set({ snapshot, pending });
  },

  reloadSnapshot: async () => {
    try {
      get().setSnapshot(await api.getSnapshot());
    } catch (e) {
      get().toast(get().t("toast.error", { e: errText(e) }), "error");
    }
  },

  refresh: async () => {
    try {
      get().setSnapshot(await api.refresh());
    } catch (e) {
      get().toast(get().t("toast.error", { e: errText(e) }), "error");
    }
  },

  saveSettings: async (patch, quiet) => {
    const cur = get().settings;
    if (!cur) return;
    const next = { ...cur, ...patch };
    set({ settings: next });
    try {
      const saved = await api.saveSettings(next);
      const lang = resolveLang(saved.language);
      if (lang !== get().lang) void api.setUiLanguage(lang);
      set({ settings: saved, lang });
      if (!quiet) get().toast(get().t("toast.saved"));
    } catch (e) {
      set({ settings: cur });
      get().toast(get().t("toast.error", { e: errText(e) }), "error");
    }
  },

  setTab: (tab) => {
    localStorage.setItem(TAB_KEY, tab);
    set({ tab });
  },
  setQuery: (query) => set({ query }),
  setSearching: (searching) => set(searching ? { searching } : { searching, query: "" }),
  setView: (view) => set({ view, adding: false }),
  setAdding: (adding) => set({ adding, view: "list" }),
  setCollapsed: (collapsed) => {
    localStorage.setItem(COLLAPSED_KEY, collapsed ? "1" : "0");
    set({ collapsed });
  },

  toast: (text, kind = "info") => {
    const id = toastSeq++;
    set({ toasts: [...get().toasts.slice(-2), { id, text, kind }] });
    setTimeout(() => get().dismissToast(id), kind === "error" ? 6000 : 2600);
  },
  dismissToast: (id) => set({ toasts: get().toasts.filter((t) => t.id !== id) }),

  toggle: async (task) => {
    const done = !(task.state === "done" || task.state === "cancelled");
    set({ pending: { ...get().pending, [task.id]: done } });
    try {
      const outcome = await api.toggleTask(task.id, done);
      const t = get().t;
      if (outcome === "created") get().toast(t("toast.recurCreated"));
      else if (outcome === "unsupported") get().toast(t("toast.recurUnsupported"));
      else get().toast(t(done ? "toast.done" : "toast.undone"));
      await get().reloadSnapshot();
    } catch (e) {
      const p = { ...get().pending };
      delete p[task.id];
      set({ pending: p });
      const msg = errText(e);
      get().toast(isConflict(msg) ? get().t("toast.conflict") : get().t("toast.error", { e: msg }), "error");
      await get().refresh();
    }
  },

  setDue: async (task, date, time) => {
    try {
      await api.setDue(task.id, date, time);
      get().toast(get().t("toast.dueSet"));
      await get().reloadSnapshot();
    } catch (e) {
      const msg = errText(e);
      get().toast(isConflict(msg) ? get().t("toast.conflict") : get().t("toast.error", { e: msg }), "error");
      await get().refresh();
    }
  },

  updateTask: async (task, text, priority) => {
    try {
      await api.updateTask(task.id, text, priority);
      get().toast(get().t("toast.updated"));
      await get().reloadSnapshot();
      return true;
    } catch (e) {
      const msg = errText(e);
      get().toast(isConflict(msg) ? get().t("toast.conflict") : get().t("toast.error", { e: msg }), "error");
      await get().refresh();
      return false;
    }
  },

  deleteTask: async (task) => {
    try {
      await api.deleteTask(task.id);
      get().toast(get().t("toast.deleted"));
      await get().reloadSnapshot();
      return true;
    } catch (e) {
      const msg = errText(e);
      get().toast(isConflict(msg) ? get().t("toast.conflict") : get().t("toast.error", { e: msg }), "error");
      await get().refresh();
      return false;
    }
  },

  addTask: async (task) => {
    try {
      const path = await api.addTask(task);
      get().toast(get().t("add.added", { path }));
      await get().reloadSnapshot();
      return true;
    } catch (e) {
      get().toast(get().t("toast.error", { e: errText(e) }), "error");
      return false;
    }
  },

  pushAlerts: (alerts) => {
    const have = new Set(get().alerts.map((a) => a.key));
    set({ alerts: [...get().alerts, ...alerts.filter((a) => !have.has(a.key))].slice(-6) });
  },
  dismissAlerts: () => set({ alerts: [] }),
  setHighlight: (highlight) => set({ highlight }),
}));
