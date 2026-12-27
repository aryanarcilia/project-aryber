import { lazy, Suspense, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button, ConfigProvider, Modal, Segmented, Switch, Tooltip } from "antd";
import {
  ChevronRight, CircleHelp, Clock3, FileSearch, FolderSearch, History,
  Fan, Laptop, LayoutGrid, LockKeyhole, Monitor, Moon, PanelLeft, ScanLine, Settings, ShieldCheck, Sun, WifiOff,
} from "lucide-react";
import darkLogo from "../src-tauri/icons/source/aryber-logo.svg";
import lightLogo from "../src-tauri/icons/source/aryber-logo-light.svg";
import { useAppearance } from "./hooks/useAppearance";
import type { Appearance } from "./config/appearance";
import { InspectorPage } from "./pages/InspectorPage";
import { CleanerPage } from "./pages/CleanerPage";
import type { Activity, PageKey } from "./types";
import "./App.css";

const DisplayPage = lazy(() => import("./pages/HardwarePage").then(m => ({ default: m.DisplayPage })));
const FanPage = lazy(() => import("./pages/HardwarePage").then(m => ({ default: m.FanPage })));

const tools = [
  { key: "overview", label: "Overview", Icon: LayoutGrid },
  { key: "inspector", label: "Metadata Inspector", Icon: FileSearch },
  { key: "cleaner", label: "Project Cleaner", Icon: FolderSearch },
  { key: "display", label: "Display", Icon: Laptop },
  { key: "fans", label: "Fan Control", Icon: Fan },
  { key: "activity", label: "Activity", Icon: History },
] as const;

function OverviewBanner() {
  return (
    <section className="panel overview-banner">
      <img src="/shield.svg" alt="" width="76" height="86" />
      <div>
        <h1>Your files stay private</h1>
        <p>Inspect hidden metadata and clean up project folders directly on your Mac.</p>
        <div className="feature-tags">
          <span><WifiOff />Offline ready</span>
          <span><LockKeyhole />No uploads</span>
          <span><ShieldCheck />Review before deleting</span>
        </div>
      </div>
      <div className="local-ring"><strong>100%</strong>Local</div>
    </section>
  );
}

function savedPage(): PageKey {
  const saved = localStorage.getItem("aryber_page");
  return tools.find(item => item.key === saved)?.key ?? "overview";
}

type LoginState = { enabled: boolean; available: boolean; error: string };

function LoginSetting() {
  const [login, setLogin] = useState<LoginState>();
  const run = (action: string, payload?: boolean) => invoke<LoginState>("hardware_control", { action, payload })
    .then(setLogin, e => setLogin({ enabled: false, available: false, error: String(e) }));
  useEffect(() => { if (isTauri()) void run("login"); }, []);
  if (!login) return null;
  return <>
    <label>Open at login<Switch checked={login.enabled} disabled={!login.available && !login.enabled}
      onChange={value => run("loginSet", value)} /></label>
    <small role="status">{login.error || (login.available || login.enabled
      ? "Aryber starts in the menu bar and restores the last fan curve and display choice."
      : "Install Aryber in Applications to use this option.")}</small>
  </>;
}

export default function App() {
  const { appearance, choose, mode, config, nativeError } = useAppearance();
  const nextMode = mode === "dark" ? "light" : "dark";
  const [page, setPage] = useState<PageKey>(savedPage);
  const [expanded, setExpanded] = useState(() => localStorage.getItem("aryber_sidebar") === "on");
  const [dialog, setDialog] = useState<"Settings" | "Help" | null>(null);
  const [activity, setActivity] = useState<Activity[]>([]);
  const [motion, setMotion] = useState(() => localStorage.getItem("aryber_motion") !== "off");
  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = listen<string>("aryber:navigate", ({ payload }) => {
      if (payload === "fans" || payload === "display") {
        setDialog(null);
        setPage(payload);
      }
    });
    return () => { void unlisten.then(stop => stop()); };
  }, []);

  useEffect(() => {
    localStorage.setItem("aryber_page", page);
    localStorage.setItem("aryber_sidebar", expanded ? "on" : "off");
  }, [page, expanded]);

  const overview = page === "overview";
  const record = (tool: Activity["tool"], title: string, detail: string) => {
    setActivity(prev => [{ tool, title, detail, time: new Date() }, ...prev].slice(0, 100));
  };

  return (
    <ConfigProvider theme={config}>
      <div className={`shell ${expanded ? "expanded" : ""} ${motion ? "" : "still"}`}>
        <header className="titlebar">
          <button className="icon-button" aria-label={expanded ? "Collapse sidebar" : "Expand sidebar"}
            aria-expanded={expanded} onClick={() => setExpanded(!expanded)}><PanelLeft /></button>
          <span>Aryber <span>—</span> {tools.find(item => item.key === page)?.label}</span>
          <div className="titlebar-actions">
            <button className="icon-button" aria-label={`Switch to ${nextMode} mode`}
              title={`Switch to ${nextMode} mode`} onClick={() => choose(nextMode)}>
              {mode === "dark" ? <Sun /> : <Moon />}
            </button>
            <button className="icon-button" aria-label="Settings" onClick={() => setDialog("Settings")}><Settings /></button>
          </div>
        </header>
        <nav className="rail" aria-label="Tools">
          {tools.map(({ key, label, Icon }) => (
            <Tooltip key={key} title={expanded ? null : label} placement="right">
              <button aria-label={label} aria-current={key === page ? "page" : undefined}
                onClick={() => setPage(key)}><Icon />{expanded && label}</button>
            </Tooltip>
          ))}
          <div className="rail-divider" />
          <button aria-label="Help" title="Help" onClick={() => setDialog("Help")}><CircleHelp />{expanded && "Help"}</button>
          <div className="brand"><img src={mode === "dark" ? darkLogo : lightLogo} alt="Aryber" />{expanded && "Aryber"}</div>
        </nav>
        <main className={`workspace ${overview ? "dashboard" : ""}`}>
          {overview && <OverviewBanner />}
          <InspectorPage page={page} navigate={setPage} record={record} />
          <CleanerPage page={page} navigate={setPage} record={record} />
          <Suspense fallback={<p>Reading hardware…</p>}>
            {page === "display" && <DisplayPage />}
            {page === "fans" && <FanPage />}
          </Suspense>
          {(overview || page === "activity") && (
            <section className="panel activity">
              <div className="section-head">
                <h2><Clock3 />{overview ? "Recent activity" : "Session activity"}</h2>
                {overview
                  ? <button className="link" onClick={() => setPage("activity")}>View all <ChevronRight /></button>
                  : <Button disabled={!activity.length} onClick={() => setActivity([])}>Clear activity</Button>}
              </div>
              {!activity.length && <div className="empty-activity"><ScanLine />File inspections and project scans will appear here.</div>}
              {activity.slice(0, overview ? 3 : undefined).map(({ tool, title, detail, time }, i) => (
                <div className="activity-row" key={i}>
                  <span className="tile">{tool === "inspector" ? <FileSearch /> : <FolderSearch />}</span>
                  <div><strong>{title}</strong><small>{detail}</small></div>
                  <time>{time.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</time>
                </div>
              ))}
            </section>
          )}
        </main>
        <Modal title={dialog} open={!!dialog} onCancel={() => setDialog(null)} footer={null}>
          {dialog === "Settings" ? (
            <div className="preferences">
              <div className="appearance-setting">
                <span>Appearance</span>
                <Segmented<Appearance> aria-label="Appearance" value={appearance} onChange={choose}
                  options={[
                    { value: "system", label: "System", icon: <Monitor /> },
                    { value: "light", label: "Light", icon: <Sun /> },
                    { value: "dark", label: "Dark", icon: <Moon /> },
                  ]} />
              </div>
              {nativeError && <small role="status">The window title bar could not match the selected appearance.</small>}
              <LoginSetting />
              <label>Show sidebar labels<Switch checked={expanded} onChange={setExpanded} /></label>
              <label>Interface animations<Switch checked={motion} onChange={value => {
                setMotion(value);
                localStorage.setItem("aryber_motion", value ? "on" : "off");
              }} /></label>
            </div>
          ) : (
            <div className="help">
              <h3>Metadata Inspector</h3>
              <p>Drop files into Overview or Metadata Inspector. Select fields to remove, then save a copy or overwrite the original. Locked fields are read-only.</p>
              <h3>Project Cleaner</h3>
              <p>Choose a folder and review scan patterns. Select items in the results list or size map. Deletion is permanent.</p>
              <h3>Privacy</h3>
              <p>Processing happens on this Mac. Activity is kept in memory for this session. The optional SynthID check opens a browser where you can choose to share an image with Google.</p>
            </div>
          )}
        </Modal>
      </div>
    </ConfigProvider>
  );
}
