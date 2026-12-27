import { useMemo, useEffect, useRef, useState } from "react";
import { Checkbox, Select, Spin, Tooltip } from "antd";
import { ArrowDown, ArrowUp, File, FolderOpen } from "lucide-react";
import type { CleanerFoundItem } from "../../types";
import { formatBytes } from "../../utils/size";

interface Props {
  items: CleanerFoundItem[];
  onToggle: (item: CleanerFoundItem) => void;
}

const rowHeight = 42;

export function ScanResultsList({ items, onToggle }: Props) {
  const [sort, setSort] = useState<"size" | "type" | "path">("size");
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
    const diff = sort === "size" ? (a.size ?? -1) - (b.size ?? -1)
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
          <Select aria-label="Sort by" value={sort} variant="borderless" onChange={setSort}
            options={[{ label: "Size", value: "size" }, { label: "Path", value: "path" }, { label: "Type", value: "type" }]} />
          <button className="icon-button" aria-label={descending ? "Sort ascending" : "Sort descending"} onClick={() => setDescending(!descending)}>
            {descending ? <ArrowDown /> : <ArrowUp />}
          </button>
        </div>
      </div>
      <div className="result-scroll" ref={list} onScroll={e => setOffset(e.currentTarget.scrollTop)}>
        <div style={{ height: items.length * rowHeight, position: "relative" }}>
          {sorted.slice(start, end).map((item, index) => (
            <Tooltip title={item.path} key={item.id} mouseEnterDelay={0.55}>
              <label className="result-row" style={{ top: (start + index) * rowHeight, height: rowHeight }}>
                <Checkbox aria-label={item.relative_path} checked={item.selected} onChange={() => onToggle(item)} />
                {item.item_type === "dir" ? <FolderOpen /> : <File />}
                <span>{item.relative_path}</span>
                <small>{item.size === null ? <Spin size="small" /> : formatBytes(item.size)}</small>
              </label>
            </Tooltip>
          ))}
        </div>
      </div>
    </section>
  );
}
