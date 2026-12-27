import { CapCutAnalyzer } from "./CapCutAnalyzer";
import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Button, Modal, Select, Switch } from "antd";
import { Boxes, Database, FileStack, FolderSearch, HardDrive, ScanLine, ShieldCheck, SlidersHorizontal } from "lucide-react";
import { formatBytes } from "../../utils/size";

export function Threshold({ value, change }: { value: number; change: (n: number) => void }) {
  return <Select aria-label="Large file threshold" value={value} onChange={change}
    options={[50, 100, 250, 500, 1024, 5120].map(n => ({ value: n, label: formatBytes(n * 1024 ** 2) + "+" }))} />;
}

type Props = {
  threshold: number;
  setThreshold: (n: number) => void;
  volumes: boolean;
  setVolumes: (v: boolean) => void;
  start: () => void;
  project: () => void;
  access: () => void;
  resume?: string;
};

export function CleanerOverview({ threshold, setThreshold, volumes, setVolumes, start, project, access, resume }: Props) {
  const [options, setOptions] = useState(false);
  const [storage, setStorage] = useState<[number, number]>();
  useEffect(() => {
    if (isTauri()) void invoke<[number, number]>("startup_storage").then(setStorage, () => setStorage(undefined));
  }, []);
  const used = storage && storage[1] ? Math.round(100 * (1 - storage[0] / storage[1])) : null;
  return <section className="panel overview-banner">
    <div className="cleaner-intro">
      <div className="cleaner-kicker"><ShieldCheck /> Local scan · Review before removal</div>
      <h1>Clean up your Mac</h1>
      <p>Find large files, caches and developer files across your Mac{volumes ? " and connected drives" : ""}.</p>
      <div className="cleaner-actions">
        <Button type="primary" size="large" icon={<ScanLine />} onClick={start}>{resume || "Scan my Mac"}</Button>
        {!resume && <>
          <Button size="large" icon={<FolderSearch />} onClick={project}>Scan a folder</Button>
          <CapCutAnalyzer />
          <button className="icon-button" aria-label="Scan options" title="Scan options" onClick={() => setOptions(true)}><SlidersHorizontal /></button>
        </>}
      </div>
      {!resume && <small>To reduce permission prompts, enable <button className="link" onClick={access}>Full Disk Access</button> before scanning.</small>}
    </div>
    <div className="disk-capacity">
      {storage && used !== null ? <>
        <div className="local-ring" style={{ background: `radial-gradient(closest-side,var(--panel) 82%,transparent 84%), conic-gradient(#ff822b ${used}%,var(--line) 0)` }}>
          <strong>{used}%</strong>used
        </div>
        <div><small><HardDrive /> Startup disk</small><strong>{formatBytes(storage[0])} free</strong><small>of {formatBytes(storage[1])}</small></div>
      </> : <img src="/shield.svg" alt="" />}
    </div>
    <div className="cleaner-coverage">
      <div><FileStack /><div>Large files<small>{formatBytes(threshold * 1024 ** 2)} and up · Downloaded installers</small></div></div>
      <div><Database /><div>Caches &amp; logs<small>App caches, old logs, temporary files</small></div></div>
      <div><Boxes /><div>Developer files<small>Xcode archives, Pods, Android, dist</small></div></div>
    </div>
    <Modal title="Mac scan options" open={options} onCancel={() => setOptions(false)}
      footer={<Button type="primary" onClick={() => setOptions(false)}>Done</Button>}>
      <div className="preferences">
        <label>Large files <Threshold value={threshold} change={setThreshold} /></label>
        <label>Include connected local drives <Switch checked={volumes} onChange={setVolumes} /></label>
      </div>
      <p>Scans your home folder, shared and custom data folders, and selected developer and cache locations. Skips system areas, other local accounts, network drives and app bundles.</p>
      <p>macOS may still ask about protected locations. In Privacy &amp; Security, add Aryber to Full Disk Access and reopen it if prompted.</p>
      <Button onClick={access}>Open Full Disk Access</Button>
    </Modal>
  </section>;
}
