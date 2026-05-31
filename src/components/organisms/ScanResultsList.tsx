import { useRef, useEffect, useState, useMemo } from "react";
import { Table, Spin, Tooltip, Typography, Button, Select } from "antd";
import type { ColumnsType, SorterResult, TableCurrentDataSource } from "antd/es/table/interface";
import {
  FolderOutlined,
  FileOutlined,
  SortAscendingOutlined,
  SortDescendingOutlined,
  SwapOutlined,
} from "@ant-design/icons";
import type { CleanerFoundItem } from "../../types";
import { parseSize } from "../../utils/size";

const { Text } = Typography;

const TABLE_HEADER_H = 39;
const TOOLBAR_H = 44; // height of sort toolbar

interface SortState {
  columnKey: string;
  order: "ascend" | "descend";
}

interface Props {
  items: CleanerFoundItem[];
  onSelectionChange: (selectedIds: string[]) => void;
}


const QUICK_SORTS: { label: string; key: string; order: "ascend" | "descend" }[] = [
  { label: "Size ↓ (largest)", key: "size", order: "descend" },
  { label: "Size ↑ (smallest)", key: "size", order: "ascend" },
  { label: "Path A→Z", key: "path", order: "ascend" },
  { label: "Path Z→A", key: "path", order: "descend" },
  { label: "Type", key: "type", order: "ascend" },
];

export function ScanResultsList({ items, onSelectionChange }: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [scrollY, setScrollY] = useState(0);
  const [sortState, setSortState] = useState<SortState>({
    columnKey: "path",
    order: "ascend",
  });

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => {
      const h = el.getBoundingClientRect().height;
      if (h > 0)
        setScrollY(Math.max(h - TABLE_HEADER_H - TOOLBAR_H, 80));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const selectedRowKeys = useMemo(
    () => items.filter((i) => i.selected).map((i) => i.id),
    [items]
  );

  const rowSelection = {
    selectedRowKeys,
    onChange: (keys: React.Key[]) => onSelectionChange(keys as string[]),
    columnWidth: 40,
  };

  // Derive sort config for antd Table from controlled state
  const sortedColumn = (key: string): "ascend" | "descend" | null =>
    sortState.columnKey === key ? sortState.order : null;

  const handleTableChange = (
    _: unknown,
    __: unknown,
    sorter: SorterResult<CleanerFoundItem> | SorterResult<CleanerFoundItem>[],
    ___: TableCurrentDataSource<CleanerFoundItem>
  ) => {
    const s = Array.isArray(sorter) ? sorter[0] : sorter;
    if (s.columnKey && s.order) {
      setSortState({ columnKey: String(s.columnKey), order: s.order });
    }
  };

  const applyQuickSort = (key: string, order: "ascend" | "descend") => {
    setSortState({ columnKey: key, order });
  };

  const currentQuickSort = QUICK_SORTS.find(
    (q) => q.key === sortState.columnKey && q.order === sortState.order
  );

  const columns: ColumnsType<CleanerFoundItem> = [
    {
      key: "type",
      title: "Type",
      width: 70,
      sortOrder: sortedColumn("type"),
      sorter: (a, b) => a.item_type.localeCompare(b.item_type),
      render: (_: unknown, record: CleanerFoundItem) =>
        record.item_type === "dir" ? (
          <FolderOutlined style={{ color: "#f59e0b", fontSize: 15 }} />
        ) : (
          <FileOutlined style={{ color: "#64748b", fontSize: 13 }} />
        ),
    },
    {
      key: "path",
      title: "Path",
      dataIndex: "relative_path",
      ellipsis: true,
      sortOrder: sortedColumn("path"),
      sorter: (a, b) => a.relative_path.localeCompare(b.relative_path),
      render: (text: string, record: CleanerFoundItem) => (
        <Tooltip title={record.path} mouseEnterDelay={0.6} placement="top">
          <Text style={{ fontSize: 13, color: "#e2e8f0" }}>{text}</Text>
        </Tooltip>
      ),
    },
    {
      key: "size",
      title: "Size",
      dataIndex: "size",
      width: 100,
      align: "right" as const,
      sortOrder: sortedColumn("size"),
      // Items still loading (size === null) sort to the bottom
      sorter: (a, b) => parseSize(a.size) - parseSize(b.size),
      render: (size: string | null) =>
        size === null ? (
          <Spin size="small" />
        ) : (
          <Text
            style={{
              fontFamily: "'SF Mono','Fira Code',monospace",
              fontSize: 12,
              color: "#f59e0b",
            }}
          >
            {size}
          </Text>
        ),
    },
  ];

  const sortIcon = sortState.order === "descend"
    ? <SortDescendingOutlined style={{ color: "#3b82f6", fontSize: 13 }} />
    : <SortAscendingOutlined style={{ color: "#3b82f6", fontSize: 13 }} />;

  return (
    <div ref={containerRef} style={{ height: "100%", overflow: "hidden", display: "flex", flexDirection: "column" }}>
      {/* ── Sort toolbar ── */}
      <div
        style={{
          height: TOOLBAR_H,
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "0 4px",
          borderBottom: "1px solid #1e2535",
          flexShrink: 0,
        }}
      >
        <SwapOutlined style={{ color: "#475569", fontSize: 13, transform: "rotate(90deg)" }} />
        <Text style={{ color: "#64748b", fontSize: 12, whiteSpace: "nowrap" }}>Sort by:</Text>
        <Select
          size="small"
          variant="borderless"
          value={currentQuickSort?.label ?? "Custom"}
          style={{ minWidth: 160, color: "#94a3b8" }}
          popupMatchSelectWidth={false}
          suffixIcon={sortIcon}
          options={QUICK_SORTS.map((q) => ({ label: q.label, value: q.label }))}
          onChange={(val) => {
            const q = QUICK_SORTS.find((s) => s.label === val);
            if (q) applyQuickSort(q.key, q.order);
          }}
        />
        <div style={{ marginLeft: "auto", display: "flex", gap: 4 }}>
          <Tooltip title="Sort ascending" mouseEnterDelay={0.5}>
            <Button
              size="small"
              type={sortState.order === "ascend" ? "primary" : "text"}
              icon={<SortAscendingOutlined />}
              onClick={() => setSortState((s) => ({ ...s, order: "ascend" }))}
              style={{ color: sortState.order === "ascend" ? undefined : "#475569" }}
            />
          </Tooltip>
          <Tooltip title="Sort descending" mouseEnterDelay={0.5}>
            <Button
              size="small"
              type={sortState.order === "descend" ? "primary" : "text"}
              icon={<SortDescendingOutlined />}
              onClick={() => setSortState((s) => ({ ...s, order: "descend" }))}
              style={{ color: sortState.order === "descend" ? undefined : "#475569" }}
            />
          </Tooltip>
        </div>
      </div>

      {/* ── Table ── */}
      <div style={{ flex: 1, overflow: "hidden" }}>
        <Table<CleanerFoundItem>
          virtual
          size="small"
          dataSource={items}
          columns={columns}
          rowKey="id"
          rowSelection={rowSelection}
          scroll={{ y: scrollY }}
          pagination={false}
          showSorterTooltip={false}
          onChange={handleTableChange}
        />
      </div>
    </div>
  );
}
