import { lazy, Suspense, useRef, useState } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Alert, Button, Checkbox, Input, Modal, Pagination, Result, Select, Spin } from "antd";
import { ArrowLeft, FolderOpen, FolderSearch, HardDrive, LockKeyhole, RefreshCw, ScanLine, Search, Trash2 } from "lucide-react";
import { allFolders, jobId } from "../config/scope";
import { ScanScope } from "../components/molecules/ScanScope";
import { ScanCategories } from "../components/molecules/ScanCategories";
import { CleanerOverview, Threshold } from "../components/organisms/CleanerOverview";
import { defaultPatterns } from "../config/patterns";
import type { CleanerFoundItem, DeleteResultItem, ProcessOwner, ToolProps } from "../types";
import { formatBytes } from "../utils/size";

const ScanResultsList = lazy(() => import("../components/organisms/ScanResultsList").then(m => ({ default: m.ScanResultsList })));
const PatternEditor = lazy(() => import("../components/molecules/PatternEditor").then(m => ({ default: m.PatternEditor })));
const SizeMap = lazy(() => import("../components/organisms/SizeMap").then(m => ({ default: m.SizeMap })));

type Mode = "mac" | "folder";
type Phase = "idle" | "scanning" | "ready" | "deleting" | "done";
type ScanEvent =
  | { kind: "found"; items: Omit<CleanerFoundItem, "selected" | "owners">[] }
  | { kind: "measured"; sizes: [number, number | null, boolean][] }
  | { kind: "scanning"; visited: number; skipped: number }
  | { kind: "walked"; skipped: number }
  | { kind: "done" };

const total = (entries: CleanerFoundItem[]) => entries.reduce((sum, item) => sum + Math.max(0, item.size ?? 0), 0);
const available = (item: CleanerFoundItem) => !item.owners.length && item.size !== null && item.size >= 0;
const desktop = "Open the Aryber desktop app to scan files on your Mac.";

export function CleanerPage({ page, navigate, record }: ToolProps) {
  const [directory, setDirectory] = useState("");
  const [mode, setMode] = useState<Mode>("mac");
  const [threshold, setThreshold] = useState(100);
  const [volumes, setVolumes] = useState(true);
  const [largeInFolder, setLargeInFolder] = useState(false);
  const [patterns, setPatterns] = useState(defaultPatterns);
  const [editing, setEditing] = useState(false);
  const [items, setItems] = useState<CleanerFoundItem[]>([]);
  const [phase, setPhase] = useState<Phase>("idle");
  const [deleteResults, setDeleteResults] = useState<DeleteResultItem[]>([]);
  const [review, setReview] = useState<number[]>([]);
  const [reviewPage, setReviewPage] = useState(1);
  const [error, setError] = useState("");
  const [listOnly, setListOnly] = useState(false);
  const scanId = useRef("");
  const [scope, setScope] = useState(allFolders);
  const [scoping, setScoping] = useState(false);
  const [measuring, setMeasuring] = useState(false);
  const [visited, setVisited] = useState(0);
  const [skipped, setSkipped] = useState(0);
  const [category, setCategory] = useState("");
  const [query, setQuery] = useState("");
  const [checking, setChecking] = useState(false);
  const [usageError, setUsageError] = useState("");
  const [detail, setDetail] = useState<CleanerFoundItem>();

  const checkUsage = async (id: string, first = false) => {
    setChecking(true);
    setDetail(undefined);
    setUsageError("");
    try {
      const usage = await invoke<Record<number, ProcessOwner[]>>("check_usage", { id });
      if (scanId.current !== id) return;
      setItems(prev => prev.map(item => {
        const owners = usage[item.id] ?? [];
        return { ...item, owners, selected: !owners.length && (first ? item.suggested : item.selected) };
      }));
    } catch (e) {
      if (scanId.current === id) setUsageError(String(e));
    } finally {
      if (scanId.current === id) setChecking(false);
    }
  };

  const pickDirectory = async () => {
    if (!isTauri()) return setError(desktop);
    try {
      setError("");
      const result = await open({ directory: true, multiple: false });
      if (typeof result === "string" && directory !== result) { setDirectory(result); setScope(allFolders); }
    } catch (e) { setError(String(e)); }
  };
  const access = () => {
    if (!isTauri()) return setError(desktop);
    void invoke("open_disk_settings").catch(e => setError(String(e)));
  };
  const reset = () => {
    if (scanId.current) void invoke("cancel_job", { id: scanId.current });
    scanId.current = "";
    setReview([]);
    setMeasuring(false);
    setChecking(false);
    setUsageError("");
    setDetail(undefined);
    setVisited(0);
    setSkipped(0);
    setError("");
    setItems([]);
    setPhase("idle");
    setDeleteResults([]);
    setListOnly(false);
    setCategory("");
    setQuery("");
  };
  const back = () => { reset(); navigate(mode === "mac" ? "overview" : "cleaner"); };
  const startScan = async (next: Mode) => {
    if (!isTauri()) return setError(desktop);
    const request = next === "mac" ? { mode: next, threshold, volumes } :
      { mode: next, root: directory, scope, patterns, threshold: largeInFolder ? threshold : null };
    reset();
    setListOnly(listOnly);
    setMode(next);
    navigate("cleaner");
    const id = jobId();
    scanId.current = id;
    setPhase("scanning");
    const channel = new Channel<ScanEvent>();
    let count = 0;
    let queue: CleanerFoundItem[] = [];
    let measured: [number, number | null, boolean][] = [];
    let frame = 0;
    const flush = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      if (scanId.current !== id || (!queue.length && !measured.length)) return;
      const additions = queue;
      const updates = measured;
      queue = [];
      measured = [];
      setItems(prev => {
        const result = prev.concat(additions);
        for (const [index, size, suggested] of updates)
          result[index] = { ...result[index], size: size ?? -1, suggested };
        return result;
      });
    };
    channel.onmessage = event => {
      if (scanId.current !== id) return;
      switch (event.kind) {
        case "found":
          count += event.items.length;
          for (const item of event.items) queue.push({ ...item, owners: [], selected: false });
          break;
        case "measured":
          measured.push(...event.sizes);
          break;
        case "scanning":
          setVisited(event.visited);
          setSkipped(event.skipped);
          return;
        case "walked":
          setMeasuring(true);
          setSkipped(event.skipped);
          break;
        case "done":
          flush();
          setPhase("ready");
          if (count) void checkUsage(id, true);
          record("cleaner", next === "mac" ? "Mac scanned" : "Folder scanned",
            (next === "mac" ? "Mac" : directory.split("/").pop() || "/") + " · " + count + " matches");
          return;
      }
      frame ||= requestAnimationFrame(flush);
    };
    try { await invoke("scan_directory", { id, request, channel }); }
    catch (e) {
      if (scanId.current === id) { reset(); setError(String(e)); if (next === "mac") navigate("overview"); }
    }
  };

  if (page !== "overview" && page !== "cleaner") return null;
  const alert = error && <Alert type="error" title={error} closable onClose={() => setError("")} />;
  if (page === "overview" || (phase === "idle" && mode === "mac")) {
    return <>
      <CleanerOverview threshold={threshold} setThreshold={setThreshold} volumes={volumes} setVolumes={setVolumes}
        resume={phase === "idle" ? undefined : phase === "scanning" ? "View scan progress" : phase === "deleting" ? "View cleanup" : "View results"}
        access={access} start={() => phase === "idle" ? startScan("mac") : navigate("cleaner")}
        project={() => { setMode("folder"); setError(""); navigate("cleaner"); }} />
      {alert}
    </>;
  }

  if (phase === "idle") return <>
    {alert}
    <section className="panel scan-setup">
      <div className="section-head"><h2>Scan a folder</h2>
        <button className="link" onClick={() => { setMode("mac"); setError(""); }}><ArrowLeft /> Mac scan</button>
      </div>
      <button className="drop-target" onClick={pickDirectory}>
        <span className="folder-art"><FolderSearch /></span>
        <strong>{directory ? "Change folder" : "Choose a project folder"}</strong>
        <small>{directory || "Customize patterns and exclude folders."}</small>
      </button>
      {directory && <Button onClick={() => setScoping(true)}>
        Scan scope · {scope.only ? scope.includes.length + " selected" : "All folders"} · {scope.excludes.length} excluded
      </Button>}
      <div className="section-head">
        <Checkbox checked={largeInFolder} onChange={e => setLargeInFolder(e.target.checked)}>Include large files</Checkbox>
        <Threshold value={threshold} change={setThreshold} />
      </div>
      {directory
        ? <Button type="primary" size="large" disabled={(!patterns.length && !largeInFolder) || (scope.only && !scope.includes.length)}
            icon={<ScanLine />} onClick={() => startScan("folder")}>Run scan</Button>
        : <Button type="primary" size="large" icon={<FolderOpen />} onClick={pickDirectory}>Choose folder</Button>}
    </section>
    <ScanCategories patterns={patterns} onChange={setPatterns} busy={false} onEdit={() => setEditing(true)} />
    {editing && <Suspense fallback={<Spin />}>
      <PatternEditor patterns={patterns} onChange={setPatterns} onClose={() => setEditing(false)} />
    </Suspense>}
    {scoping && <ScanScope root={directory} value={scope} onChange={setScope} onClose={() => setScoping(false)} />}
  </>;

  const selected = items.filter(i => i.selected);
  const failed = deleteResults.filter(r => !r.success);
  const rescan = () => startScan(mode);
  if (phase === "deleting") return <div className="scan-state"><Spin />Rechecking and moving {selected.length} items to Trash…</div>;
  if (phase === "done") return <section className="panel scan-summary">
    <Result status={failed.length ? "warning" : "success"}
      title={failed.length ? "Some items could not be moved" : "Moved to Trash"}
      subTitle={`${deleteResults.length - failed.length} moved · ${failed.length} skipped. Space becomes available when you empty Trash.`}
      extra={<><Button type="primary" onClick={rescan}>Rescan</Button><Button onClick={back}>Close</Button></>} />
    {failed.map(r => <Alert key={r.path} type="error" title={r.path} description={r.note} />)}
  </section>;

  const scanning = phase === "scanning";
  const busy = scanning || checking || !!usageError;
  const inUse = items.filter(i => i.owners.length);
  const suggestions = items.filter(i => i.suggested && available(i));
  const pending = items.filter(i => i.size === null).length;
  const unknown = items.filter(i => i.size === -1).length;
  const groups = new Map<string, number>();
  const term = query.toLowerCase().trim();
  const isLarge = (item: CleanerFoundItem) => item.item_type === "file" && (item.size ?? 0) >= threshold * 1024 ** 2;
  const visible = items.filter(item => {
    groups.set(item.category, (groups.get(item.category) || 0) + 1);
    if (item.category !== "Large files" && (mode === "mac" || largeInFolder) && isLarge(item))
      groups.set("Large files", (groups.get("Large files") || 0) + 1);
    const match = category === "selected" ? item.selected : category === "suggested" ? item.suggested && available(item)
      : category === "in-use" ? item.owners.length > 0
      : category === "Large files" ? isLarge(item)
      : !category || item.category === category;
    return match && (!term || item.path.toLowerCase().includes(term) ||
      item.owners.some(owner => [owner.name, owner.example, String(owner.pid)].some(v => v.toLowerCase().includes(term))));
  });
  const toggle = (item: CleanerFoundItem) => {
    if (item.owners.length) return setDetail(item);
    if (!busy && available(item)) setItems(prev => {
      const next = prev.slice();
      next[item.id] = { ...item, selected: !item.selected };
      return next;
    });
  };
  const selectVisible = () => {
    const ids = new Set(visible.filter(available).map(i => i.id));
    setItems(prev => prev.map(i => ids.has(i.id) ? { ...i, selected: true } : i));
  };
  const handleDelete = async () => {
    if (busy || !selected.length) return;
    setReview([]);
    setPhase("deleting");
    setError("");
    try {
      const results = await invoke<DeleteResultItem[]>("trash_items", { id: scanId.current, itemIds: selected.map(i => i.id) });
      setDeleteResults(results);
      setPhase("done");
      record("cleaner", "Cleanup", `${results.filter(r => r.success).length} of ${results.length} items moved to Trash`);
    } catch (e) { setError(String(e)); setPhase("ready"); }
  };
  const status = checking ? "Checking open files…" : measuring ? `Measuring ${pending} folders…` : `Scanning… ${visited ? visited.toLocaleString() + " checked" : ""}`;
  const hidden = selected.length - visible.filter(i => i.selected).length;
  const title = mode === "mac" ? volumes ? "Mac & connected drives" : "This Mac" : directory;
  const filtered = !!category || !!term;
  const clearFilter = () => { setQuery(""); setCategory(""); };

  return <>
    {alert}
    <div className={`scan-workspace merged-scan ${listOnly ? "list-only" : ""}`}>
      <div className="panel scan-heading">
        <div className="scan-path">
          <Button icon={<ArrowLeft />} title="Back to scan setup" aria-label="Back to scan setup" disabled={scanning} onClick={back} />
          <div className="scan-title"><h2 title={title}>{title}</h2>
            <small role="status">{scanning || checking ? status : `${items.length.toLocaleString()} matches · ${formatBytes(total(items))} on disk`}</small>
          </div>
          {scanning ? <Button onClick={back}>Stop</Button> :
            <Button icon={<RefreshCw />} title="Rescan" aria-label="Rescan" onClick={rescan} />}
          {!!items.length && <Button onClick={() => setListOnly(!listOnly)}>{listOnly ? "Size map" : "List view"}</Button>}
        </div>
        {!!items.length && <div className="scan-filters">
          <Select aria-label="Filter by category" value={category} onChange={setCategory}
            options={[{ label: "All categories", value: "" }, { label: `Selected (${selected.length})`, value: "selected" },
              { label: `In use (${inUse.length})`, value: "in-use" },
              { label: `Suggested (${suggestions.length})`, value: "suggested" },
              ...[...groups].sort(([a], [b]) => a.localeCompare(b)).map(([value, n]) => ({ value, label: `${value} (${n})` }))]} />
          <Input allowClear aria-label="Search results" placeholder="File, path, app or PID" prefix={<Search />} value={query} onChange={e => setQuery(e.target.value)} />
          {filtered && <button className="link" onClick={clearFilter}>Reset</button>}
        </div>}
        {!scanning && !!items.length && <div className="usage-strip" role="status">
          {usageError ? <span className="usage-error">{usageError} Cleanup paused.</span>
            : checking ? <span><Spin size="small" /> Checking running processes…</span>
            : inUse.length ? <>
              <button className="link usage-filter" onClick={() => { setCategory("in-use"); setQuery(""); }}>
                <LockKeyhole /> {inUse.length} in use
              </button>
              <span>{formatBytes(total(inUse))} excluded · Click a lock to see the process.</span>
            </> : <span>{category === "in-use" ? "Released items can now be selected in All categories." : "No open files detected."}</span>}
          <Button size="small" disabled={checking} onClick={() => checkUsage(scanId.current)}>Check again</Button>
        </div>}
        {(skipped > 0 || unknown > 0) && <small className="scan-notice">{[
          skipped > 0 && `${skipped} unavailable entries skipped`, unknown > 0 && `${unknown} incomplete folders locked`,
        ].filter(Boolean).join(" · ")}.
          {mode === "mac" && <button className="link" onClick={access}>Full Disk Access</button>}</small>}
      </div>
      {visible.length ? <Suspense fallback={<Spin />}>
        <ScanResultsList items={visible} onToggle={toggle} busy={busy} onError={setError} />
        {!listOnly && <SizeMap items={visible} onToggle={toggle} busy={busy} onList={() => setListOnly(true)} />}
      </Suspense> : <div className="scan-state">
        {scanning || checking ? <><Spin size="large" />{status}</> :
          <Result icon={<HardDrive />} title={filtered ? "No items match your filters" : "No matching items"}
            subTitle={skipped ? "Some locations could not be read." : undefined}
            extra={<Button onClick={filtered ? clearFilter : back}>{filtered ? "Clear filters" : "Back to setup"}</Button>} />}
      </div>}
      {!!items.length && <footer className="selection-bar">
        {!!suggestions.length && <Button disabled={busy} title="Restore only suggested tool caches and diagnostic logs older than 30 days"
          onClick={() => setItems(prev => prev.map(i => ({ ...i, selected: i.suggested && available(i) })))}>Suggested ({suggestions.length})</Button>}
        <Button disabled={busy || !visible.some(available)} onClick={selectVisible}>{filtered ? "Select visible" : "Select all"}</Button>
        <Button disabled={busy || !selected.length} onClick={() => setItems(prev => prev.map(i => ({ ...i, selected: false })))}>Clear all</Button>
        <span>{selected.length} selected{hidden > 0 && ` · ${hidden} hidden`}</span>
        <strong>{formatBytes(total(selected))}</strong>
        <Button type="primary" icon={<Trash2 />} disabled={!selected.length || busy} onClick={() => { setReviewPage(1); setReview(selected.map(i => i.id)); }}>Review</Button>
      </footer>}
    </div>
    <Modal open={!!detail} title="In use" onCancel={() => setDetail(undefined)}
      footer={<><Button onClick={() => setDetail(undefined)}>Close</Button>
        <Button type="primary" onClick={() => checkUsage(scanId.current)}>Check again</Button></>}>
      <p className="usage-path">{detail?.path}</p>
      <div className="usage-owners">{detail?.owners.map(owner => <div key={owner.pid}>
        <strong>{owner.name}</strong> <small>PID {owner.pid}</small>
        {owner.example && <p>{owner.example}</p>}
      </div>)}</div>
      <p>Aryber skips this item. Finish the task or close the app, then check again to make it selectable.</p>
    </Modal>
    <Modal open={!!review.length} width={660} title={`Move ${selected.length} ${selected.length === 1 ? "item" : "items"} to Trash?`}
      onCancel={() => setReview([])} onOk={handleDelete} okText="Move to Trash" okButtonProps={{ danger: true, disabled: !selected.length }}>
      <p>{formatBytes(total(selected))} on disk. Selected folders include all their contents. Quit related apps first. Space is reclaimed after you empty Trash.</p>
      <small>Open files are checked again before cleanup. Items in use will be skipped automatically.</small>
      {hidden > 0 && <Alert type="warning" title={`${hidden} selections outside your filters are included below.`} />}
      {selected.some(i => i.category === "Xcode archives") && <Alert type="warning" title="Keep archives for distributed builds. You may need them to diagnose crashes." />}
      <ul key={reviewPage} className="delete-list">
        {review.slice((reviewPage - 1) * 50, reviewPage * 50).map(id => items[id]).map(i => <li key={i.id}>
          <Checkbox checked={i.selected} onChange={() => toggle(i)}>{i.path} · {formatBytes(i.size ?? 0)}</Checkbox>
        </li>)}
      </ul>
      <Pagination size="small" hideOnSinglePage current={reviewPage} pageSize={50} total={review.length}
        showSizeChanger={false} onChange={setReviewPage} />
    </Modal>
  </>;
}
