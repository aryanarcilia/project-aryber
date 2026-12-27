import { useEffect, useState } from "react";
import { Button, Checkbox, Input, Modal, Segmented, Spin, Tag } from "antd";
import { ChevronRight, Folder } from "lucide-react";
import { Channel, invoke } from "@tauri-apps/api/core";

import { allFolders, jobId, type Scope } from "../../config/scope";

type Response = { kind: "batch"; paths: string[] } | { kind: "done"; skipped: number; truncated: boolean };
const within = (path: string, branch: string) => path === branch || path.startsWith(branch + "/");
const pruned = (path: string) => [".git", "node_modules"].includes(path.split("/").pop()!);

interface Props {
  root: string;
  value: Scope;
  onChange: (scope: Scope) => void;
  onClose: () => void;
}

export function ScanScope({ root, value, onChange, onClose }: Props) {
  const [scope, setScope] = useState(value);
  const [parent, open] = useState("");
  const [query, search] = useState("");
  const [paths, setPaths] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [note, setNote] = useState("");
  const [limit, setLimit] = useState(100);
  const { only, includes, excludes } = scope;
  const parts = parent.split("/").filter(Boolean);
  const visit = (path: string) => { open(path); search(""); };
  const rule = (path: string, exclude: boolean) => {
    const key = exclude ? "excludes" : "includes";
    const active = scope[key];
    const next = active.includes(path) ? active.filter(p => p !== path)
      : [...active.filter(p => !within(p, path)), path];
    setScope({ ...scope, [key]: next,
      ...(exclude ? { includes: includes.filter(p => !within(p, path)) } : {}) });
  };
  useEffect(() => {
    let live = true;
    const id = "folders-" + jobId();
    let started = false;
    const timer = setTimeout(() => {
      started = true;
      const channel = new Channel<Response>();
      channel.onmessage = msg => {
        if (!live) return;
        if (msg.kind === "batch") setPaths(prev => prev.concat(msg.paths));
        else {
          setLoading(false);
          setPaths(prev => [...prev].sort((a, b) => a.localeCompare(b)));
          setNote(msg.truncated ? "Showing 500 matches. Refine your search." : msg.skipped ? msg.skipped + " unavailable folders" : "");
        }
      };
      setPaths([]); setLoading(true); setNote(""); setLimit(100);
      invoke("browse_folders", { root, parent: query.trim() ? "" : parent, query, channel, id })
        .catch(e => { if (live) { setNote(String(e)); setLoading(false); } });
    }, query ? 240 : 0);
    return () => { live = false; clearTimeout(timer); if (started) void invoke("cancel_job", { id }); };
  }, [root, parent, query]);

  return (
    <Modal open title="Scan scope" width={680} onCancel={onClose} okText="Use scope"
      okButtonProps={{ disabled: only && !includes.length }} onOk={() => { onChange(scope); onClose(); }}>
      <p className="scope-path">{root}</p>
      <Segmented value={only ? "chosen" : "all"} options={[{ label: "All folders", value: "all" }, { label: "Only selected", value: "chosen" }]}
        onChange={v => setScope({ ...scope, only: v === "chosen", includes: [] })} />
      <div className="tools-row">
        <Input value={query} allowClear placeholder="Search all subfolders by name or path" onChange={e => search(e.target.value)} />
        {loading && <Spin size="small" />}
      </div>
      <div className="tools-row">
        <Button size="small" onClick={() => visit("")}>Root</Button>
        {!query && parts.map((part, i) => <button className="link" key={i} onClick={() => visit(parts.slice(0, i + 1).join("/"))}>
          <ChevronRight />{part}</button>)}
        <span className="spacer" /><small>{note}</small>
      </div>
      <div className="scope-list">
        {!paths.length && !loading && <small>No folders found</small>}
        {paths.slice(0, limit).map(path => {
          const excluded = excludes.some(p => within(path, p));
          const locked = pruned(path);
          const included = !only || includes.some(p => within(path, p));
          const partial = !excluded && (included ? excludes : includes).some(p => p !== path && within(p, path));
          return <div className="scope-entry" key={path}>
            <Checkbox aria-label={"Scan " + path} indeterminate={partial} checked={included && !excluded}
              disabled={(excluded && !excludes.includes(path)) || (only && (locked || (included && !includes.includes(path))))}
              onChange={() => rule(path, !only || excluded)} />
            <button className="link" title={path} disabled={locked || excluded} onClick={() => visit(path)}>
              <Folder /><span>{query ? path : path.split("/").pop()}</span>{!locked && <ChevronRight />}</button>
            <Button size="small" disabled={excluded && !excludes.includes(path)} onClick={() => rule(path, true)}>
              {excludes.includes(path) ? "Restore" : excluded ? "Excluded" : "Exclude"}
            </Button>
          </div>;
        })}
        {paths.length > limit && <Button onClick={() => setLimit(limit + 100)}>Show more folders</Button>}
      </div>
      <div className="tools-row">
        <strong>{only ? includes.length + " selected" : "All folders"} · {excludes.length} excluded</strong>
        <span className="spacer" /><Button size="small" onClick={() => setScope(allFolders)}>Reset</Button>
      </div>
      <div className="rule-tags">{[...includes, ...excludes].map(path => <Tag key={path} closable
        color={excludes.includes(path) ? "red" : "green"}
        onClose={e => { e.preventDefault(); rule(path, excludes.includes(path)); }}>{path}</Tag>)}</div>
    </Modal>
  );
}
