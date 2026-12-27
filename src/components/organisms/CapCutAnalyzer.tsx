import { useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Alert, Button, Checkbox, Input, Modal, Select, Spin } from "antd";
import { Archive, ChevronRight, Clapperboard, FolderOpen, Play, RefreshCw, Search, Trash2 } from "lucide-react";
import type { DeleteResultItem, ProcessOwner } from "../../types";

type Item = {
  name: string; group: string; revision: number | null; kind: "draft" | "render" | "cache" | "support";
  bytes: number; stamp: string; path: string; modified: number; issue: string | null;
  external: string[]; missing: string[]; required: string[]; owners: ProcessOwner[];
};
type Report = { items: Item[]; skipped: number; running: boolean };
type Tab = "draft" | "render" | "other";
const labels = { draft: "Projects", render: "SmartCrop", other: "Caches & staging" };
const size = (n: number) => n >= 1e9 ? (n / 1e9).toFixed(2) + " GB" : n >= 1e6 ? (n / 1e6).toFixed(1) + " MB" : Math.ceil(n / 1000) + " KB";
const sum = (items: Item[]) => items.reduce((s, i) => s + i.bytes, 0);
const section = (i: Item): Tab => i.kind === "draft" || i.kind === "render" ? i.kind : "other";
const protectedItem = (i: Item) => !!(i.issue || i.required.length || i.missing.length || i.owners.length || section(i) === "other");
const media = /\.(mp4|mov|m4v|mkv|webm|wav|mp3|m4a|aac|flac|aif|aiff|jpg|jpeg|png|webp|heic|gif|srt)$/i;

export function CapCutAnalyzer() {
  const [visible, setVisible] = useState(false);
  const [report, setReport] = useState<Report>();
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [tab, setTab] = useState<Tab>("draft");
  const [sort, setSort] = useState("size");
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(new Set<string>());
  const [compare, setCompare] = useState(new Map<string, number>());
  const [review, setReview] = useState<"trash" | "backup">();
  const [confirmed, setConfirmed] = useState(false);
  const [include, setInclude] = useState(false);
  const items = report?.items ?? [];
  const picks = items.filter(i => selected.has(i.path));
  const unreadable = items.filter(i => i.issue).length;
  const sources = Array.from(new Set(picks.flatMap(i => i.external.filter(p => !i.missing.includes(p) && media.test(p)))));
  const blocked = !!busy || !picks.length || report?.running;
  const trashBlocked = blocked || !!report?.skipped || picks.some(protectedItem);

  const run = async (message: string, fn: () => Promise<void>) => {
    setBusy(message);
    setError("");
    setNotice("");
    try { await fn(); } catch (e) { setError(String(e)); } finally { setBusy(""); }
  };
  const scan = async () => {
    setReport(undefined);
    setCompare(new Map());
    setSelected(new Set());
    if (!isTauri()) throw new Error("Open Aryber on your Mac to analyze CapCut.");
    setReport(await invoke<Report>("capcut_scan"));
  };
  const refresh = () => run("Checking drafts, media links and open files…", scan);
  const show = (path: string) => void revealItemInDir(path).catch(e => setError(String(e)));
  const select = (list: Item[], on: boolean) => setSelected(prev => {
    const next = new Set(prev);
    for (const i of list) { if (on) next.add(i.path); else next.delete(i.path); }
    return next;
  });
  const action = () => {
    const args = { picks: picks.map(({ path, stamp }) => ({ path, stamp })) };
    setReview(undefined);
    if (review === "backup") return run("Copying files and verifying their contents…", async () => {
      const folder = await invoke<string | null>("capcut_backup", { ...args, sources: include ? sources : [] });
      if (folder) setNotice("Verified copies saved in " + folder + ". Test restoration before removing originals.");
    });
    return run("Rechecking dependencies and moving items to Trash…", async () => {
      const results = await invoke<DeleteResultItem[]>("capcut_trash", args);
      const failed = results.filter(r => !r.success);
      setNotice((results.length - failed.length) + " moved to Trash. Space is reclaimed when Trash is emptied.");
      await scan();
      if (failed.length) setError(failed.length + " skipped. " + failed[0].note);
    });
  };
  const byGroup = new Map<string, Item[]>();
  for (const i of items.filter(i => section(i) === tab)) {
    const key = i.kind === "draft" ? i.group : i.path;
    if (!byGroup.has(key)) byGroup.set(key, []);
    byGroup.get(key)!.push(i);
  }
  const groups = [...byGroup.values()].filter(list => list.some(i =>
    [i.name, i.issue, ...i.required, ...i.owners.map(o => o.name)].join(" ").toLowerCase().includes(query.trim().toLowerCase())
  )).map(list => list.sort((a,b) => (b.revision ?? -1) - (a.revision ?? -1)))
    .sort((a,b) => sort === "name" ? a[0].name.localeCompare(b[0].name) : sort === "date" ?
      Math.max(...b.map(i => i.modified)) - Math.max(...a.map(i => i.modified)) : sum(b) - sum(a));
  const row = (i: Item) => <div key={i.path} className="cc-item">
    {section(i) !== "other" && <Checkbox aria-label={i.name} disabled={!!busy || !!i.owners.length}
      checked={selected.has(i.path)} onChange={e => select([i], e.target.checked)} />}
    <div className="cc-info">
      <strong title={i.path}>{i.name}</strong>
      <small>{new Date(i.modified * 1000).toLocaleDateString()} · {i.kind === "support" ? "Project data" : i.kind === "cache" ? "App cache" : i.kind === "render" ? "Rendered video" : "Draft"}
        {protectedItem(i) && section(i) !== "other" && " · Protected"}</small>
      {i.owners.map(o => <small className="cc-warning" key={o.pid}>In use by {o.name} · PID {o.pid}</small>)}
      {i.issue && <small className="cc-warning">{i.issue}</small>}
      {!!i.required.length && <small className="cc-warning">Used by {i.required.join(", ")}</small>}
      {!!i.missing.length && <details className="cc-warning"><summary>{i.missing.length} missing or inaccessible</summary>
        {i.missing.map(p => <small key={p}>{p}</small>)}</details>}
      {!!i.external.length && <details><summary>{i.external.length} external media paths</summary>
        {i.external.map(p => <small key={p}>{p}</small>)}</details>}
    </div>
    <b>{size(i.bytes)}</b>
    {i.kind === "render" && <Button aria-label="Preview video" title="Quick Look" icon={<Play />} onClick={() => void invoke("capcut_preview", { path:i.path }).catch(e => setError(String(e)))} />}
    <Button aria-label="Show in Finder" title="Show in Finder" icon={<FolderOpen />} onClick={() => show(i.path)} />
  </div>;

  return <>
    <Button icon={<Clapperboard />} size="large" onClick={() => { setVisible(true); void refresh(); }}>CapCut</Button>
    <Modal open={visible} width={890} centered title="CapCut storage" className="cc-modal"
      closable={!busy} mask={{ closable: !busy }} keyboard={!busy} onCancel={() => {setVisible(false); setReport(undefined);}}
      footer={<div className="cc-actions">
        <span>{picks.length} selected · <strong>{size(sum(picks))}</strong></span>
        <Button disabled={!picks.length || !!busy} onClick={() => setSelected(new Set())}>Clear selection</Button>
        <Button icon={<Archive />} disabled={blocked} onClick={() => {setInclude(false); setReview("backup");}}>Back up</Button>
        <Button type="primary" disabled={trashBlocked} icon={<Trash2 />} onClick={() => {setConfirmed(false); setReview("trash");}}>Review</Button>
      </div>}>
      <div className="cc-content">
        {error && <Alert type="error" title={error} />}
        {notice && <Alert type="success" title={notice} />}
        {busy && <div role="status" className="cc-status"><Spin size="small" />{busy}</div>}
        {!report && !busy && <Button onClick={refresh}>Retry</Button>}
        {report && <>
          <div className="cc-tabs">{(Object.keys(labels) as Tab[]).map(key => {
            const list = items.filter(i => section(i) === key);
            return <button key={key} aria-pressed={tab === key} onClick={() => { setTab(key);setQuery(""); }}>
              {labels[key]} · {list.length}<strong>{size(sum(list))}</strong>
            </button>;
          })}</div>
          <div className="cc-toolbar">
            <Input allowClear aria-label="Filter CapCut files" placeholder="Search projects, files or apps" value={query} prefix={<Search />} onChange={e => setQuery(e.target.value)} />
            <Select aria-label="Sort CapCut files" value={sort} onChange={setSort} options={[{value:"size",label:"Largest first"},{value:"date",label:"Newest first"},{value:"name",label:"Name"}]} />
            <Button disabled={!!busy} icon={<RefreshCw />} onClick={refresh}>Rescan</Button>
          </div>
          <div className="cc-notes">
            {report.running && <div className="cc-warning">Quit CapCut and rescan before backing up or moving items to Trash.</div>}
            {!!(unreadable || report.skipped) && <div className="cc-warning">{unreadable} protected or unreadable · {report.skipped} skipped. Some links may be unknown.</div>}
            {tab === "other" ? "Read only. Manage caches in CapCut settings. Keep staging and project data." :
              tab === "draft" ? "Review whole drafts. Repeated media may still be needed by each revision." :
              "Preview renders before removing them. Some may be the only copy."}
          </div>
          <div className="cc-scroll" key={tab}>
            {!groups.length && <p>No matching items.</p>}
            {groups.map(list => {
              if (list.length === 1) return row(list[0]);
              const first = list[0];
              const older = list.filter(i => i.revision !== null && i.revision < (first.revision ?? 0) && !protectedItem(i));
              return <details key={first.group} className="cc-group">
                <summary><ChevronRight /><strong>{first.group}</strong><small>{list.length} versions</small><b>{size(sum(list))}</b></summary>
                <div className="cc-versions">
                  {!!older.length && <Button size="small" disabled={!!busy}
                    onClick={() => {select(list,false); select(older,true);}}>Select older · {size(sum(older))}</Button>}
                  <Button size="small" disabled={!!busy} onClick={() => run("Comparing media by content…", async () => {
                    const bytes = await invoke<number>("capcut_compare",{group:first.group});
                    setCompare(prev => new Map(prev).set(first.group,bytes));
                  })}>Compare media</Button>
                  {compare.has(first.group) && <small>{size(compare.get(first.group)!)} repeated in media folders</small>}
                </div>
                {list.map(row)}
              </details>;
            })}
          </div>
        </>}
      </div>
    </Modal>
    <Modal open={!!review} title={review === "trash" ? "Move selected CapCut data to Trash?" : "Back up selected CapCut files"}
      onCancel={() => setReview(undefined)} onOk={action} okText={review === "trash" ? "Move to Trash" : "Choose destination"}
      okButtonProps={{ danger:review === "trash",disabled:review === "trash" ? !confirmed || trashBlocked : blocked }}>
      <p>{picks.length} selected across all tabs · {size(sum(picks))} on disk</p>
      <ul className="cc-review">{picks.map(i => <li key={i.path}>{i.name} · {size(i.bytes)}</li>)}</ul>
      {review === "trash" ? <>
        <p>Removing a whole draft loses its editable timeline and local media. CapCut may still list missing drafts. Some links may be undetected. Emptying Trash makes removal permanent.</p>
        <Checkbox checked={confirmed} onChange={e=>setConfirmed(e.target.checked)}>I checked the versions, renders and backups I want to keep.</Checkbox>
      </> : <>
        <p>Copies whole drafts and selected renders, verifies the bytes and writes restore.json with the original paths. No files are removed. This is a file backup. Test the restored project separately.</p>
        {!!sources.length && <><Checkbox checked={include} onChange={e=>setInclude(e.target.checked)}>Also copy {sources.length} linked media files (may download cloud files)</Checkbox>
          <details><summary>Review source paths</summary><div className="cc-review">{sources.map(p=><small key={p}>{p}</small>)}</div></details></>}
        <p>Missing, unsupported or undetected sources and effects may need to be restored manually.</p>
      </>}
    </Modal>
  </>;
}
