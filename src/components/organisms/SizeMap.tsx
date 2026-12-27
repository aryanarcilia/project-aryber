import { LockKeyhole } from "lucide-react";
import { useMemo } from "react";
import { packSiblings } from "d3-hierarchy";
import type { CleanerFoundItem } from "../../types";
import { formatBytes } from "../../utils/size";

interface Props {
  items: CleanerFoundItem[];
  busy: boolean;
  onToggle: (item: CleanerFoundItem) => void;
  onList: () => void;
}

interface Bubble {
  item: CleanerFoundItem | null;
  bytes: number;
  label: string;
  key: string | number;
}

export function SizeMap({ items, onToggle, onList, busy }: Props) {
  const { circles, width, height, total } = useMemo(() => {
    const limit = 9;
    let total = 0;
    let complete = true;
    const sorted: { item: CleanerFoundItem; bytes: number }[] = [];
    for (const item of items) {
      const bytes = Math.max(0, item.size ?? 0);
      total += bytes;
      if (item.size == null || item.size < 0) complete = false;
      if (sorted.length === limit && sorted[limit - 1].bytes >= bytes) continue;
      const index = sorted.findIndex(v => v.bytes < bytes);
      sorted.splice(index < 0 ? sorted.length : index, 0, { item, bytes });
      if (sorted.length > limit) sorted.pop();
    }
    const nodes: Bubble[] = sorted.slice(0, limit).map(({ item, bytes }) => ({
      item, bytes, key: item.id, label: item.relative_path.split("/").pop() ?? item.relative_path,
    }));
    const others = items.length - sorted.length;
    if (others) {
      nodes.push({ item: null, bytes: total - sorted.reduce((sum, entry) => sum + entry.bytes, 0),
        label: `+${others} more`, key: "others" });
    }
    // Retain a readable minimum radius for tiny items and pending sizes.
    const max = Math.max(1, ...nodes.map(node => node.bytes));
    const sized = nodes.map(node => ({ ...node, r: 48 + 92 * Math.sqrt(node.bytes / max) }));
    const more = others ? sized.pop() : undefined;
    const circles = packSiblings(sized);
    // Keep the list shortcut outside the cluster of selectable files.
    if (more) {
      const x = Math.min(...circles.map(c => c.x - c.r)) - more.r;
      circles.push({ ...more, x, y: circles[0].y });
    }
    const left = Math.min(...circles.map(c => c.x - c.r));
    const top = Math.min(...circles.map(c => c.y - c.r));
    const width = Math.max(...circles.map(c => c.x + c.r)) - left;
    const height = Math.max(...circles.map(c => c.y + c.r)) - top;
    for (const circle of circles) {
      circle.x -= left;
      circle.y -= top;
    }
    return { circles, width, height, total: complete ? total : 0 };
  }, [items]);

  return (
    <div className="size-map" role="group" aria-label="Size map">
      <div className="bubble-pack" style={{ aspectRatio: width / height, width: `min(100%, ${100 * width / height}cqh, ${width * 1.4}px)` }}>
        <div className="map-rings" aria-hidden="true" />
        {circles.map(({ item, label, bytes, key, x, y, r }, index) => {
          const share = total > 0 && bytes > 0 ? Math.round(100 * bytes / total) : null;
          const tone = !item ? "more" : index === 0 ? "largest" : index >= 6 ? "outer" : "inner";
          const size = item ? item.size === null ? "…" : formatBytes(item.size) : formatBytes(bytes);
          return (
            <button key={key} disabled={!!item && !item.owners.length && (busy || item.size === null || item.size < 0)} className={`bubble ${tone}${item?.owners.length ? " in-use" : ""}`}
              style={{ left: `${x / width * 100}%`, top: `${y / height * 100}%`, width: `${(2 * r - 20) / width * 100}%` }}
              aria-label={item?.relative_path ?? "View all items"} aria-pressed={item?.owners.length ? undefined : item?.selected} aria-description={item?.owners.length ? "In use by " + item.owners[0].name : size}
              title={item ? `${item.relative_path} · ${size}${item.owners.length ? " · In use by " + item.owners.map(o => o.name + " (PID " + o.pid + ")").join(", ") : ""}` : "View all items"}
              onClick={() => item ? onToggle(item) : onList()}>
              {!!item?.owners.length && <LockKeyhole />}
              <span className="bubble-label">{label}</span>
              <strong>{size}</strong>
              {item && share !== null && <small>{share || "<1"}% of total</small>}
            </button>
          );
        })}
      </div>
    </div>
  );
}
