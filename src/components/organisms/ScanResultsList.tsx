import { useMemo, useEffect, useRef, useState } from "react";
import { Checkbox, Select, Spin, Tooltip } from "antd";
import { ArrowDown, ArrowUp, File, FolderOpen, FolderSearch, LockKeyhole } from "lucide-react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { CleanerFoundItem } from "../../types";
import { formatBytes } from "../../utils/size";

interface Props {
  items: CleanerFoundItem[];
  busy: boolean;
  onError: (message: string) => void;
  onToggle: (item: CleanerFoundItem) => void;
}

const rowHeight = 68;

export function ScanResultsList({ items, onToggle, busy, onError }: Props) {
  const [sort, setSort] = useState<"size" | "type" | "path" | "modified" | "category">("size");
  const [descending, setDescending] = useState(true);
  const list = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  const [offset, setOffset] = useState(0);
  useEffect(() => {
    const el = list.current!;
    const observer = new ResizeObserver(() => setHeight(el.clientHeight));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  const sorted = useMemo(() => [...items].sort((a, b) => {
    if (sort === "size" && (a.size === null || b.size === null))
      return Number(a.size === null) - Number(b.size === null);
    const diff = sort === "modified" ? a.modified - b.modified
      : sort === "category" ? a.category.localeCompare(b.category)
      : sort === "size" ? (a.size ?? -1) - (b.size ?? -1)
      : sort === "type" ? a.item_type.localeCompare(b.item_type) : a.relative_path.localeCompare(b.relative_path);
    return descending ? -diff : diff;
  }), [items, sort, descending]);
  const start = Math.max(0, Math.floor(offset / rowHeight) - 5);
  const end = Math.ceil((offset + height) / rowHeight) + 5;

  return (
    <section className="panel result-list">
      <div className="section-head">
        <h2><FolderOpen />{items.length} {items.length === 1 ? "item" : "items"}</h2>
        <div className="sort-controls">
          <Select aria-label="Sort by" popupMatchSelectWidth={125} value={sort} variant="borderless" onChange={setSort}
            options={[{ label: "Size", value: "size" }, { label: "Path", value: "path" }, { label: "Type", value: "type" },
              { label: "Modified", value: "modified" }, { label: "Category", value: "category" }]} />
          <button className="icon-button" aria-label={descending ? "Sort ascending" : "Sort descending"} onClick={() => setDescending(!descending)}>
            {descending ? <ArrowDown /> : <ArrowUp />}
          </button>
        </div>
      </div>
      <div className="result-scroll" ref={list} onScroll={e => setOffset(e.currentTarget.scrollTop)}>
        <div style={{ height: items.length * rowHeight, position: "relative" }}>
          {sorted.slice(start, end).map((item, index) => (
            <div className="result-row" key={item.id} style={{ top: (start + index) * rowHeight, height: rowHeight }}>
              <Tooltip title={item.path + " · " + new Date(item.modified * 1000).toLocaleDateString()} mouseEnterDelay={0.55}>
                <label>
                  {item.owners.length ? <button type="button" className="usage-lock" aria-label={"Show processes for " + item.relative_path}
                    onClick={() => onToggle(item)}><LockKeyhole /></button> :
                  <Checkbox aria-label={item.relative_path} disabled={busy || item.size === null || item.size < 0}
                    checked={item.selected} onChange={() => onToggle(item)} />}
                  {item.item_type === "dir" ? <FolderOpen /> : <File />}
                  <span className="result-info">
                    <strong>{item.relative_path.split("/").pop()}</strong>
                    {item.owners.length ? <small className="usage-label">
                      In use · {item.owners[0].name} · PID {item.owners[0].pid}{item.owners.length > 1 && " +" + (item.owners.length - 1)}
                    </small> : <small>{item.suggested && <b>Suggested · </b>}{item.category}</small>}
                    <small dir="rtl"><bdi>{item.relative_path}</bdi></small>
                  </span>
                  <small>{item.size === null ? <Spin size="small" /> : item.size < 0 ? "Locked" : formatBytes(item.size)}</small>
                </label>
              </Tooltip>
              <button className="icon-button" title="Show in Finder" aria-label={"Show in Finder " + item.relative_path}
                onClick={() => void revealItemInDir(item.path).catch(e => onError(String(e)))}><FolderSearch /></button>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
