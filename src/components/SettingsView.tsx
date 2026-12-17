import { ArrowLeft, Bell, FolderPlus, Power, RefreshCw, Trash2, Wand2 } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { api, errText } from "../api";
import { useStore } from "../store";
import type { AppInfo, Settings, ThemeName } from "../types";
import { Licenses } from "./Licenses";
import { Button, IconButton, Toggle, cx } from "./ui";

const THEMES: ThemeName[] = ["system", "light", "dark", "midnight", "aurora", "paper", "forest"];
const THEME_SWATCH: Record<ThemeName, [string, string]> = {
  system: ["#f4f4f6", "#1d1e22"],
  light: ["#f7f7f9", "#6d5dfc"],
  dark: ["#1d1e22", "#8b7dff"],
  midnight: ["#0f1530", "#5aa9ff"],
  aurora: ["#1b1430", "#2ee6b8"],
  paper: ["#f6efe2", "#b4532a"],
  forest: ["#14231c", "#7bd389"],
};
const ACCENTS = ["", "#6d5dfc", "#3b82f6", "#14b8a6", "#22c55e", "#f59e0b", "#ef4444", "#ec4899"];

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-b border-line px-3 py-3 last:border-0">
      <h3 className="mb-2 text-[0.72rem] font-semibold uppercase tracking-wide text-fg-3">{title}</h3>
      <div className="space-y-2">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div>
      <div className="mb-1 text-[0.85rem]">{label}</div>
      {children}
      {hint && <div className="mt-0.5 text-[0.72rem] leading-snug text-fg-3">{hint}</div>}
    </div>
  );
}

/** 입력 중엔 바로 저장하지 않고, 칸을 벗어나거나 Enter 를 누르면 저장한다. */
function TextField({
  value,
  onCommit,
  placeholder,
  className,
}: {
  value: string;
  onCommit: (v: string) => void;
  placeholder?: string;
  className?: string;
}) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  const commit = () => v !== value && onCommit(v);
  return (
    <input
      className={cx("field w-full", className)}
      value={v}
      placeholder={placeholder}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
    />
  );
}

const numList = (s: string) =>
  [...new Set(s.split(/[,\s]+/).filter(Boolean).map(Number).filter((n) => Number.isFinite(n) && n >= 0))].sort((a, b) => b - a);

function Segmented<T extends string>({ value, options, onChange }: { value: T; options: { v: T; label: string }[]; onChange: (v: T) => void }) {
  return (
    <div className="flex rounded-md border border-line bg-sunken p-0.5">
      {options.map((o) => (
        <button
          key={o.v}
          type="button"
          onClick={() => onChange(o.v)}
          className={cx(
            "h-6 flex-1 rounded px-1.5 text-[0.78rem] transition-colors",
            value === o.v ? "bg-active font-medium text-fg" : "text-fg-3 hover:text-fg-2",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export function SettingsView() {
  const t = useStore((s) => s.t);
  const settings = useStore((s) => s.settings);
  const snapshot = useStore((s) => s.snapshot);
  const { saveSettings, setView, toast, refresh } = useStore.getState();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [showLicenses, setShowLicenses] = useState(false);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => {});
  }, []);

  if (!settings) return null;
  const save = (patch: Partial<Settings>) => void saveSettings(patch, true);
  const rem = settings.reminders;

  const addVault = async () => {
    try {
      const p = await api.pickFolder();
      if (p && !settings.vaults.includes(p)) save({ vaults: [...settings.vaults, p] });
    } catch (e) {
      toast(t("toast.error", { e: errText(e) }), "error");
    }
  };
  const detect = async () => {
    const found = await api.detectVaults().catch(() => [] as string[]);
    const add = found.filter((p) => !settings.vaults.includes(p));
    if (add.length) save({ vaults: [...settings.vaults, ...add] });
    else toast(t("set.detectNone"));
  };

  return (
    <div className="scroll min-h-0 flex-1 overflow-y-auto">
      <div className="flex items-center gap-1 px-2 pb-1">
        <IconButton title={t("btn.back")} onClick={() => setView("list")}>
          <ArrowLeft size={16} />
        </IconButton>
        <h2 className="text-[0.95rem] font-semibold">{t("set.title")}</h2>
      </div>

      <Section title={t("set.vaults")}>
        <p className="text-[0.75rem] leading-snug text-fg-3">{t("set.vaultsHint")}</p>
        <ul className="space-y-1">
          {settings.vaults.map((v, i) => {
            const st = snapshot?.vaults[i];
            return (
              <li key={v} className="flex items-center gap-1.5 rounded-md border border-line bg-sunken px-2 py-1">
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[0.85rem] font-medium">{v.split(/[\\/]/).filter(Boolean).pop()}</div>
                  <div className={cx("truncate text-[0.7rem]", st && !st.ok ? "text-bad" : "text-fg-3")} title={v}>
                    {st && !st.ok ? t("set.missing") : v}
                  </div>
                </div>
                <IconButton title={t("set.remove")} onClick={() => save({ vaults: settings.vaults.filter((x) => x !== v) })}>
                  <Trash2 size={14} />
                </IconButton>
              </li>
            );
          })}
        </ul>
        <div className="flex flex-wrap gap-1.5">
          <Button onClick={() => void addVault()}>
            <FolderPlus size={14} />
            {t("set.addVault")}
          </Button>
          <Button variant="ghost" onClick={() => void detect()}>
            <Wand2 size={14} />
            {t("set.detect")}
          </Button>
          <Button variant="ghost" onClick={() => void refresh()}>
            <RefreshCw size={14} />
            {t("btn.refresh")}
          </Button>
        </div>
        {snapshot && (
          <div className="text-[0.72rem] text-fg-3">
            {t("scan.info", { files: snapshot.files, ms: snapshot.millis })}
            {snapshot.errors.length > 0 && (
              <span className="text-warn" title={snapshot.errors.join("\n")}>
                {" · "}
                {t("scan.errors", { n: snapshot.errors.length })}
              </span>
            )}
          </div>
        )}
        <Row label={t("set.exclude")} hint={t("set.excludeHint")}>
          <TextField
            value={settings.exclude.join(", ")}
            onCommit={(v) => save({ exclude: v.split(",").map((x) => x.trim()).filter(Boolean) })}
          />
        </Row>
        <Row label={t("set.globalFilter")} hint={t("set.globalFilterHint")}>
          <TextField value={settings.globalFilter} placeholder="#task" onCommit={(v) => save({ globalFilter: v.trim() })} />
        </Row>
      </Section>

      <Section title={t("set.newTask")}>
        {settings.vaults.length > 1 && (
          <Row label={t("set.inboxVault")}>
            <select className="field w-full" value={settings.inboxVault} onChange={(e) => save({ inboxVault: Number(e.target.value) })}>
              {settings.vaults.map((v, i) => (
                <option key={v} value={i}>
                  {v.split(/[\\/]/).filter(Boolean).pop()}
                </option>
              ))}
            </select>
          </Row>
        )}
        <Row label={t("set.inbox")} hint={t("set.inboxHint")}>
          <TextField value={settings.inboxPath} placeholder="Inbox.md" onCommit={(v) => save({ inboxPath: v.trim() || "Inbox.md" })} />
        </Row>
        <Row label={t("set.style")}>
          <Segmented
            value={settings.write.defaultStyle}
            options={[
              { v: "emoji", label: t("set.styleEmoji") },
              { v: "dataview", label: t("set.styleDataview") },
            ]}
            onChange={(v) => save({ write: { ...settings.write, defaultStyle: v } })}
          />
        </Row>
        <Toggle label={t("set.stampDone")} checked={settings.write.stampDone} onChange={(v) => save({ write: { ...settings.write, stampDone: v } })} />
        <Toggle label={t("set.createdDate")} checked={settings.addCreatedDate} onChange={(v) => save({ addCreatedDate: v })} />
      </Section>

      <Section title={t("set.reminders")}>
        <Toggle label={t("set.remindersOn")} checked={rem.enabled} onChange={(v) => save({ reminders: { ...rem, enabled: v } })} />
        <div className={cx("space-y-2", !rem.enabled && "pointer-events-none opacity-50")}>
          <Row label={t("set.daysBefore")}>
            <TextField value={rem.daysBefore.join(", ")} onCommit={(v) => save({ reminders: { ...rem, daysBefore: numList(v) } })} />
          </Row>
          <Row label={t("set.atTime")}>
            <input
              type="time"
              className="field"
              value={rem.atTime}
              onChange={(e) => e.target.value && save({ reminders: { ...rem, atTime: e.target.value } })}
            />
          </Row>
          <Row label={t("set.minutesBefore")}>
            <TextField value={rem.minutesBefore.join(", ")} onCommit={(v) => save({ reminders: { ...rem, minutesBefore: numList(v) } })} />
          </Row>
          <Toggle label={t("set.overdueDaily")} checked={rem.overdueDaily} onChange={(v) => save({ reminders: { ...rem, overdueDaily: v } })} />
          <Toggle label={t("set.sound")} checked={settings.sound} onChange={(v) => save({ sound: v })} />
          <Button onClick={() => void api.testNotification()}>
            <Bell size={14} />
            {t("set.test")}
          </Button>
        </div>
      </Section>

      <Section title={t("set.appearance")}>
        <Row label={t("set.theme")}>
          <div className="grid grid-cols-4 gap-1.5">
            {THEMES.map((th) => (
              <button
                key={th}
                type="button"
                onClick={() => save({ theme: th })}
                className={cx(
                  "flex flex-col items-center gap-1 rounded-md border p-1 text-[0.7rem] transition-colors",
                  settings.theme === th ? "border-accent text-fg" : "border-line text-fg-3 hover:border-line-strong",
                )}
              >
                <span
                  className="h-5 w-full rounded"
                  style={{ background: `linear-gradient(135deg, ${THEME_SWATCH[th][0]} 55%, ${THEME_SWATCH[th][1]} 55%)` }}
                />
                {t(`theme.${th}`)}
              </button>
            ))}
          </div>
        </Row>
        <Row label={t("set.accent")}>
          <div className="flex flex-wrap items-center gap-1.5">
            {ACCENTS.map((c) => (
              <button
                key={c || "default"}
                type="button"
                title={c || t("set.accentDefault")}
                aria-label={c || t("set.accentDefault")}
                onClick={() => save({ accent: c })}
                className={cx(
                  "size-6 rounded-full border-2 transition-transform hover:scale-110",
                  settings.accent === c ? "border-fg" : "border-transparent",
                )}
                style={{ background: c || "conic-gradient(var(--accent) 0 50%, transparent 0) , var(--sunken)" }}
              />
            ))}
            <input
              type="color"
              aria-label={t("set.accent")}
              className="size-6 cursor-pointer rounded border-0 bg-transparent p-0"
              value={settings.accent || "#6d5dfc"}
              onChange={(e) => save({ accent: e.target.value })}
            />
          </div>
        </Row>
        <Row label={`${t("set.opacity")} · ${settings.opacity}%`}>
          <input
            type="range"
            min={20}
            max={100}
            step={1}
            className="w-full accent-[var(--accent)]"
            value={settings.opacity}
            onChange={(e) => useStore.setState({ settings: { ...settings, opacity: Number(e.target.value) } })}
            onPointerUp={(e) => save({ opacity: Number((e.target as HTMLInputElement).value) })}
            onKeyUp={(e) => save({ opacity: Number((e.target as HTMLInputElement).value) })}
          />
        </Row>
        <Row label={`${t("set.fontScale")} · ${settings.fontScale}%`}>
          <input
            type="range"
            min={80}
            max={140}
            step={5}
            className="w-full accent-[var(--accent)]"
            value={settings.fontScale}
            onChange={(e) => useStore.setState({ settings: { ...settings, fontScale: Number(e.target.value) } })}
            onPointerUp={(e) => save({ fontScale: Number((e.target as HTMLInputElement).value) })}
            onKeyUp={(e) => save({ fontScale: Number((e.target as HTMLInputElement).value) })}
          />
        </Row>
        <Toggle label={t("set.compact")} checked={settings.compact} onChange={(v) => save({ compact: v })} />
        <Toggle label={t("set.showPath")} checked={settings.showPath} onChange={(v) => save({ showPath: v })} />
        <Toggle label={t("set.showDoneToday")} checked={settings.showDoneToday} onChange={(v) => save({ showDoneToday: v })} />
        <Row label={t("set.upcomingDays")}>
          <input
            type="number"
            min={1}
            max={90}
            className="field w-20"
            value={settings.upcomingDays}
            onChange={(e) => {
              const n = Number(e.target.value);
              if (n >= 1 && n <= 90) save({ upcomingDays: n });
            }}
          />
        </Row>
      </Section>

      <Section title={t("set.window")}>
        <Row label={t("set.windowLevel")}>
          <Segmented
            value={settings.windowLevel}
            options={[
              { v: "normal", label: t("set.levelNormal") },
              { v: "top", label: t("set.levelTop") },
              { v: "bottom", label: t("set.levelBottom") },
            ]}
            onChange={(v) => save({ windowLevel: v })}
          />
        </Row>
        <Toggle label={t("set.skipTaskbar")} checked={settings.skipTaskbar} onChange={(v) => save({ skipTaskbar: v })} />
        <Toggle label={t("set.autostart")} checked={settings.autostart} onChange={(v) => save({ autostart: v })} />
        <Toggle label={t("set.closeToTray")} checked={settings.closeToTray} onChange={(v) => save({ closeToTray: v })} />
      </Section>

      <Section title={t("set.language")}>
        <Segmented
          value={settings.language}
          options={[
            { v: "system", label: t("set.langSystem") },
            { v: "ko", label: "한국어" },
            { v: "en", label: "English" },
          ]}
          onChange={(v) => save({ language: v })}
        />
      </Section>

      <Section title={t("set.about")}>
        <div className="text-[0.8rem] leading-relaxed text-fg-2">
          <div>
            VaultTasks {info?.version ?? ""} · {info?.os ?? ""} · MIT
          </div>
          {info && (
            <div className="truncate text-[0.72rem] text-fg-3" title={info.settingsPath}>
              {t("set.settingsFile")}: {info.settingsPath}
            </div>
          )}
        </div>
        <div className="flex flex-wrap gap-1.5">
          <Button variant="ghost" onClick={() => setShowLicenses((v) => !v)}>
            {t("set.licenses")}
          </Button>
          <Button variant="danger" onClick={() => void api.quitApp()}>
            <Power size={14} />
            {t("set.quit")}
          </Button>
        </div>
        {showLicenses && <Licenses />}
      </Section>
    </div>
  );
}
