import { lazy, Suspense, useRef, useState } from "react";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { allFolders, jobId } from "../config/scope";
import { ScanScope } from "../components/molecules/ScanScope";
import { open } from "@tauri-apps/plugin-dialog";
import { Alert, Button, Modal, Progress, Result, Spin } from "antd";
import { ArrowLeft, FolderOpen, FolderSearch, HardDrive, RefreshCw, ScanLine, Trash2 } from "lucide-react";
import { ScanCategories } from "../components/molecules/ScanCategories";
import { defaultPatterns } from "../config/patterns";
import type { CleanerFoundItem, DeleteResultItem, ToolProps } from "../types";
import { formatBytes } from "../utils/size";

const ScanResultsList = lazy(() => import("../components/organisms/ScanResultsList").then(m => ({ default: m.ScanResultsList })));

const PatternEditor = lazy(() => import("../components/molecules/PatternEditor").then(m => ({ default: m.PatternEditor })));

const SizeMap = lazy(() => import("../components/organisms/SizeMap").then(m => ({ default: m.SizeMap })));

type Phase = "idle" | "scanning" | "ready" | "deleting" | "done";
type ScanEvent =
  | { kind: "found"; items: Omit<CleanerFoundItem, "selected">[] }
  | { kind: "measured"; sizes: [number, number | null][] }
  | { kind: "walked"; skipped: number }
  | { kind: "done" };

export function CleanerPage({ page, navigate, record }: ToolProps) {
  const [directory, setDirectory] = useState("");
  const [patterns, setPatterns] = useState(defaultPatterns);
  const [editing, setEditing] = useState(false);
  const [items, setItems] = useState<CleanerFoundItem[]>([]);
  const [phase, setPhase] = useState<Phase>("idle");
  const [deleteResults, setDeleteResults] = useState<DeleteResultItem[]>([]);
  const [deleteModal, setDeleteModal] = useState(false);
  const [error, setError] = useState("");
  const [listOnly, setListOnly] = useState(false);
  const scanId = useRef("");
  const [scope, setScope] = useState(allFolders);
  const [scoping, setScoping] = useState(false);
  const [measuring, setMeasuring] = useState(false);

  const pickDirectory = async () => {
    if (!isTauri()) return setError("Open the Aryber desktop app to scan folders on your Mac.");
    try {
      setError("");
      const result = await open({ directory: true, multiple: false });
      if (typeof result === "string" && directory !== result) { setDirectory(result); setScope(allFolders); }
    } catch (e) {
      setError(String(e));
    }
  };

  const reset = () => {
    if (scanId.current) void invoke("cancel_job", { id: scanId.current });
    scanId.current = "";
    setDeleteModal(false);
    setMeasuring(false);
    setError("");
    setItems([]);
    setPhase("idle");
    setDeleteResults([]);
    setListOnly(false);
  };

  const changePatterns = (next: string[]) => {
    if (next.length === patterns.length && next.every((p, i) => p === patterns[i])) return;
    reset();
    setPatterns(next);
  };

  const startScan = async () => {
    if (!directory || !patterns.length || (scope.only && !scope.includes.length)) return;
    const showList = listOnly;
    reset();
    setListOnly(showList);
    const id = jobId();
    scanId.current = id;
    setPhase("scanning");
    const channel = new Channel<ScanEvent>();
    let count = 0;
    let queue: CleanerFoundItem[] = [];
    const measured = new Map<number, number>();
    let frame = 0;
    const flush = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      if (scanId.current !== id || (!queue.length && !measured.size)) return;
      const additions = queue;
      queue = [];
      const updates = [...measured];
      measured.clear();
      setItems(prev => {
        const next = prev.concat(additions);
        for (const [index, size] of updates) next[index] = { ...next[index], size };
        return next;
      });
    };
    channel.onmessage = event => {
      if (scanId.current !== id) return;
      switch (event.kind) {
        case "found":
          count += event.items.length;
          for (const item of event.items) queue.push({ ...item, selected: true });
          break;
        case "measured":
          for (const [index, bytes] of event.sizes) measured.set(index, bytes ?? -1);
          break;
        case "walked":
          setMeasuring(true);
          if (event.skipped) setError(event.skipped + " unavailable entries skipped. Results may be incomplete.");
          break;
        case "done":
          flush();
          setPhase("ready");
          record("cleaner", "Project scanned", (directory.split("/").pop() || "/") + " · " + count + " matches");
          return;
      }
      frame ||= requestAnimationFrame(flush);
    };
    try {
      await invoke("scan_directory", { id, root: directory, scope, patterns, channel });
    } catch (e) {
      if (scanId.current === id) { reset(); setError(String(e)); }
    }
  };

  const selected = items.filter(i => i.selected);
  const toggle = (item: CleanerFoundItem) =>
    setItems(prev => prev.map(i => i.id === item.id ? { ...i, selected: !i.selected } : i));
  const selectAll = (value: boolean) =>
    setItems(prev => prev.map(i => ({ ...i, selected: value })));
  const handleDelete = async () => {
    setDeleteModal(false);
    setPhase("deleting");
    setError("");
    try {
      const results = await invoke<DeleteResultItem[]>("delete_items", { id: scanId.current, itemIds: selected.map(i => i.id) });
      setDeleteResults(results);
      setPhase("done");
      record("cleaner", "Project cleanup", `${results.filter(r => r.success).length} of ${results.length} items deleted`);
    } catch (e) {
      setError(String(e));
      setPhase("ready");
    }
  };

  const overview = page === "overview";
  if (!overview && page !== "cleaner") return null;

  const busy = phase === "scanning" || phase === "deleting";
  const failed = deleteResults.filter(r => !r.success);
  const total = (entries: CleanerFoundItem[]) =>
    entries.reduce((sum, item) => sum + Math.max(0, item.size ?? 0), 0);
  const totalBytes = total(items);
  const selectedBytes = total(selected);
  const pending = items.filter(i => i.size === null).length;
  const unknown = items.filter(i => i.size === -1).length;
  const results = phase === "ready" || phase === "scanning";

  return (
    <>
      {!overview && error && <Alert type="error" title={error} closable onClose={() => setError("")} />}
      {!overview && phase === "idle" && (
        <section className="panel scan-setup">
          <h2>Project Cleaner</h2>
          <button className="drop-target" onClick={pickDirectory}>
            <span className="folder-art"><FolderSearch /></span>
            <strong>{directory ? "Change folder" : "Choose a project folder"}</strong>
            <small>{directory || "Scan for build outputs, caches and dependencies."}</small>
          </button>
          {directory && <Button onClick={() => setScoping(true)}>
            Scan scope · {scope.only ? scope.includes.length + " selected" : "All folders"} · {scope.excludes.length} excluded
          </Button>}
          {directory
            ? <Button type="primary" size="large" disabled={!patterns.length} icon={<ScanLine />} onClick={startScan}>Run scan</Button>
            : <Button type="primary" size="large" icon={<FolderOpen />} onClick={pickDirectory}>Choose folder</Button>}
          <small>{patterns.length ? "Review results before deleting anything." : "Enable at least one scan pattern."}</small>
        </section>
      )}
      {(overview || phase === "idle") && (
        <ScanCategories patterns={patterns} onChange={changePatterns} busy={busy}
          onEdit={() => setEditing(true)} onOpen={overview ? () => navigate("cleaner") : undefined} />
      )}

      {!overview && results && (
        <div className={`scan-workspace ${listOnly ? "list-only" : ""}`}>
          <div className="panel scan-stats">
            <div className="section-head">
              <h2><HardDrive />Total found</h2><strong>{formatBytes(totalBytes)}</strong>
            </div>
            <Progress status="normal" percent={totalBytes ? selectedBytes / totalBytes * 100 : 0} showInfo={false} size="small" />
          </div>
          <div className="scan-path">
            <Button icon={<ArrowLeft />} title="Back to scan setup" aria-label="Back to scan setup" disabled={busy} onClick={reset} />
            <Button icon={<RefreshCw />} title="Rescan" aria-label="Rescan" disabled={busy || !patterns.length} onClick={startScan} />
            <span title={directory}>{directory}</span>
            {busy && <Button onClick={reset}>Stop</Button>}
            {!!items.length && <Button onClick={() => setListOnly(!listOnly)}>{listOnly ? "Size map" : "List view"}</Button>}
          </div>
          {items.length ? (
            <>
              <Suspense fallback={<Spin />}>
                <ScanResultsList items={items} onToggle={toggle} />
              </Suspense>
              {!listOnly && (
                <Suspense fallback={<Spin />}>
                  <SizeMap items={items} onToggle={toggle} onList={() => setListOnly(true)} />
                </Suspense>
              )}
              <footer className="selection-bar">
                <Button onClick={() => selectAll(true)} disabled={busy}>Select all</Button>
                <Button onClick={() => selectAll(false)} disabled={busy}>Clear</Button>
                {busy && <><Spin size="small" />{measuring ? "Measuring…" : "Scanning…"}</>}
                <small>{pending ? `${pending} sizes pending` : unknown ? `${unknown} unknown sizes` : ""}</small>
                <span>{selected.length} selected</span>
                <strong>{selected.length ? formatBytes(selectedBytes) : "0 B"}</strong>
                <Button type="primary" icon={<Trash2 />} disabled={!selected.length || busy}
                  onClick={() => setDeleteModal(true)}>Review & delete</Button>
              </footer>
            </>
          ) : (
            <div className="scan-state">
              {busy ? <><Spin size="large" />Scanning folder…</> :
                <Result status="success" title="No matching items" subTitle="Try another folder or change the scan patterns."
                  extra={<Button onClick={reset}>Back to setup</Button>} />}
            </div>
          )}
        </div>
      )}
      {!overview && phase === "deleting" && <div className="scan-state"><Spin />Deleting {selected.length} items…</div>}
      {!overview && phase === "done" && (
        <section className="panel scan-summary">
          <Result status={failed.length ? "warning" : "success"}
            title={failed.length ? "Cleanup finished with errors" : "Cleanup complete"}
            subTitle={`${deleteResults.length - failed.length} deleted · ${failed.length} failed`}
            extra={<><Button type="primary" onClick={startScan} disabled={!patterns.length}>Rescan</Button><Button onClick={reset}>Close</Button></>} />
          {failed.map(r => <Alert key={r.path} type="error" title={r.path} description={r.note} />)}
        </section>
      )}
      {editing && <Suspense fallback={<Spin />}>
        <PatternEditor patterns={patterns} onChange={changePatterns} onClose={() => setEditing(false)} />
      </Suspense>}
      {scoping && <ScanScope root={directory} value={scope} onChange={setScope} onClose={() => setScoping(false)} />}
      <Modal open={deleteModal} title={`Permanently delete ${selected.length} ${selected.length === 1 ? "item" : "items"}?`}
        onCancel={() => setDeleteModal(false)} onOk={handleDelete} okText="Delete permanently" okButtonProps={{ danger: true }}>
        <Alert type="warning" showIcon title="This cannot be undone." description="Selected folders and everything inside them will be removed from disk." />
        {deleteModal && <ul className="delete-list">{selected.map(i => <li key={i.id}>{i.path}</li>)}</ul>}
      </Modal>
    </>
  );
}
