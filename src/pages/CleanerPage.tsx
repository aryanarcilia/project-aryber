import { useState, useRef, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Button, Space, Typography, Divider, Modal, Alert, Result, Spin, Badge,
} from "antd";
import {
  FolderOpenOutlined, PlayCircleOutlined, DeleteOutlined,
  ReloadOutlined, CheckCircleOutlined, WarningOutlined,
} from "@ant-design/icons";
import { PatternEditor } from "../components/molecules/PatternEditor";
import { ScanResultsList } from "../components/organisms/ScanResultsList";
import type { CleanerFoundItem, DeleteResultItem } from "../types";
import { parseSize, formatBytes } from "../utils/size";

const { Text } = Typography;

type Phase = "idle" | "scanning" | "ready" | "deleting" | "done";

let idCounter = 0;
const uid = () => String(++idCounter);

const SIZE_CONCURRENCY = 6;

const DEFAULT_PATTERNS: string[] = [
  "node_modules", ".DS_Store", "build", "dist", ".cache",
  ".gradle", ".dart_tool", "__pycache__", ".pytest_cache",
  ".next", ".nuxt", ".parcel-cache", "vendor", "Pods",
  ".idea", ".flutter-plugins", ".flutter-plugins-dependencies",
  "*.log", "*.tmp",
];

export function CleanerPage() {
  const [directory, setDirectory] = useState<string>("");
  const [patterns, setPatterns] = useState<string[]>(DEFAULT_PATTERNS);
  const [items, setItems] = useState<CleanerFoundItem[]>([]);
  const [phase, setPhase] = useState<Phase>("idle");
  const [deleteResults, setDeleteResults] = useState<DeleteResultItem[]>([]);
  const [deleteModal, setDeleteModal] = useState(false);

  const itemsRef = useRef<CleanerFoundItem[]>([]);

  // ── Pick directory ──────────────────────────────────────────────────────

  const pickDirectory = async () => {
    const result = await open({ directory: true, multiple: false });
    if (typeof result === "string") setDirectory(result);
  };

  // ── Scan ────────────────────────────────────────────────────────────────

  const startScan = useCallback(async () => {
    if (!directory) return;
    setPhase("scanning");
    setItems([]);
    itemsRef.current = [];

    const sizeQueue: string[] = [];
    let running = 0;

    const processQueue = () => {
      while (sizeQueue.length > 0 && running < SIZE_CONCURRENCY) {
        const path = sizeQueue.shift()!;
        running++;
        invoke<string>("get_item_size", { path })
          .then((size) => {
            setItems((prev) => {
              const next = prev.map((i) => i.path === path ? { ...i, size } : i);
              itemsRef.current = next;
              return next;
            });
          })
          .finally(() => { running--; processQueue(); });
      }
    };

    const unlistenFound = await listen<{ path: string; relative_path: string; item_type: string }>(
      "cleaner:found",
      (event) => {
        const incoming: CleanerFoundItem = {
          id: uid(),
          path: event.payload.path,
          relative_path: event.payload.relative_path,
          item_type: event.payload.item_type as "dir" | "file",
          size: null,
          selected: true,
        };
        setItems((prev) => {
          const next = [...prev, incoming];
          itemsRef.current = next;
          return next;
        });
        sizeQueue.push(event.payload.path);
        processQueue();
      }
    );

    const unlistenComplete = await listen<number>("cleaner:complete", () => {
      setPhase("ready");
      unlistenFound();
      unlistenComplete();
    });

    try {
      await invoke("scan_directory", { path: directory, patterns });
    } catch {
      unlistenFound();
      unlistenComplete();
      setPhase("idle");
    }
  }, [directory, patterns]);

  // ── Selection ───────────────────────────────────────────────────────────

  // Called by the virtual Table's rowSelection.onChange with the full new set
  const handleSelectionChange = (selectedIds: string[]) => {
    const idSet = new Set(selectedIds);
    setItems((prev) => {
      const next = prev.map((i) => ({ ...i, selected: idSet.has(i.id) }));
      itemsRef.current = next;
      return next;
    });
  };

  const selectAll = () =>
    handleSelectionChange(itemsRef.current.map((i) => i.id));

  const clearAll = () => handleSelectionChange([]);

  // ── Delete ──────────────────────────────────────────────────────────────

  const handleDelete = async () => {
    setDeleteModal(false);
    setPhase("deleting");
    const selected = itemsRef.current.filter((i) => i.selected).map((i) => i.path);
    try {
      const results = await invoke<DeleteResultItem[]>("delete_items", { paths: selected });
      setDeleteResults(results);
      setPhase("done");
    } catch {
      setPhase("ready");
    }
  };

  // ── Derived ─────────────────────────────────────────────────────────────

  const selectedItems = items.filter((i) => i.selected);
  const deletedCount = deleteResults.filter((r) => r.success).length;
  const failedCount = deleteResults.filter((r) => !r.success).length;

  const { totalBytes, selectedBytes, pendingCount } = useMemo(() => {
    let total = 0;
    let selected = 0;
    let pending = 0;
    for (const item of items) {
      const bytes = parseSize(item.size);
      if (bytes < 0) { pending++; continue; }
      total += bytes;
      if (item.selected) selected += bytes;
    }
    return { totalBytes: total, selectedBytes: selected, pendingCount: pending };
  }, [items]);

  const reset = () => {
    setPhase("idle");
    setItems([]);
    setDeleteResults([]);
  };

  const showResults = items.length > 0 && phase !== "deleting" && phase !== "done";
  const showToolbar = (phase === "ready" || phase === "scanning") && items.length > 0;

  // ── Render ──────────────────────────────────────────────────────────────

  return (
    <div className="cleaner-page">

      {/* ── Config (fixed height) ── */}
      <div className="cleaner-config">
        <div className="cleaner-config__dir">
          <Text style={{ color: "#94a3b8", fontSize: 13, flexShrink: 0, marginRight: 10 }}>
            Directory
          </Text>
          <div className="cleaner-config__dir-path" onClick={pickDirectory}>
            <FolderOpenOutlined style={{ color: "#f59e0b", marginRight: 6 }} />
            <Text style={{ color: directory ? "#e2e8f0" : "#4a5568", fontSize: 13 }}>
              {directory || "Click to choose a directory to scan…"}
            </Text>
          </div>
          <Space style={{ marginLeft: 12 }}>
            <Button
              type="primary"
              icon={<PlayCircleOutlined />}
              disabled={!directory || phase === "scanning" || phase === "deleting"}
              loading={phase === "scanning"}
              onClick={startScan}
            >
              {phase === "scanning" ? "Scanning…" : "Scan"}
            </Button>
            {(phase === "ready" || phase === "done") && (
              <Button icon={<ReloadOutlined />} onClick={reset}>Reset</Button>
            )}
          </Space>
        </div>

        <Divider style={{ borderColor: "#2e3347", margin: "10px 0" }} />

        <div className="cleaner-config__patterns">
          <Text style={{ color: "#94a3b8", fontSize: 11, display: "block", marginBottom: 6, textTransform: "uppercase", letterSpacing: "0.06em" }}>
            Scan patterns
          </Text>
          <PatternEditor patterns={patterns} onChange={setPatterns} />
        </div>
      </div>

      {/* ── Toolbar ── */}
      {showToolbar && (
        <div className="cleaner-toolbar">
          <Space size="small" align="center">
            <Badge count={items.length} color="#3b82f6" overflowCount={9999}>
              <Text style={{ color: "#94a3b8", fontSize: 13, paddingRight: 8 }}>Found</Text>
            </Badge>
            <Divider type="vertical" style={{ borderColor: "#2e3347" }} />
            <Text style={{ color: "#94a3b8", fontSize: 13 }}>{selectedItems.length} selected</Text>
            <Button size="small" onClick={selectAll} disabled={phase === "scanning"}>Select all</Button>
            <Button size="small" onClick={clearAll} disabled={phase === "scanning"}>Clear</Button>
          </Space>
          <Button
            type="primary" danger
            icon={<DeleteOutlined />}
            disabled={selectedItems.length === 0 || phase === "scanning"}
            onClick={() => setDeleteModal(true)}
          >
            Delete {selectedItems.length > 0 ? `${selectedItems.length} items` : ""}
          </Button>
        </div>
      )}

      {/* ── Storage summary ── */}
      {showToolbar && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 0,
            padding: "6px 16px",
            background: "linear-gradient(90deg, #0f1623 0%, #131929 100%)",
            borderBottom: "1px solid #1e2535",
            flexShrink: 0,
          }}
        >
          {/* Total */}
          <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-start", minWidth: 140 }}>
            <Text style={{ color: "#7c8ea8", fontSize: 10, textTransform: "uppercase", letterSpacing: "0.07em" }}>
              Total found
            </Text>
            <Text
              style={{
                color: "#e2e8f0",
                fontSize: 18,
                fontFamily: "'SF Mono','Fira Code',monospace",
                fontWeight: 600,
                lineHeight: 1.2,
              }}
            >
              {formatBytes(totalBytes)}
            </Text>
          </div>

          {/* Arrow */}
          <div style={{ flex: 1, display: "flex", alignItems: "center", padding: "0 12px" }}>
            <div style={{ height: 1, flex: 1, background: "#1e2535" }} />
            <Text style={{ color: "#475569", padding: "0 8px", fontSize: 13 }}>→</Text>
            <div style={{ height: 1, flex: 1, background: "#1e2535" }} />
          </div>

          {/* Selected */}
          <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", minWidth: 160 }}>
            <Text style={{ color: "#7c8ea8", fontSize: 10, textTransform: "uppercase", letterSpacing: "0.07em" }}>
              Selected to delete
            </Text>
            <Text
              style={{
                color: selectedBytes > 0 ? "#ef4444" : "#64748b",
                fontSize: 18,
                fontFamily: "'SF Mono','Fira Code',monospace",
                fontWeight: 700,
                lineHeight: 1.2,
              }}
            >
              {formatBytes(selectedBytes)}
            </Text>
          </div>

          {/* Pending note */}
          {pendingCount > 0 && (
            <Text
              style={{
                color: "#64748b",
                fontSize: 11,
                marginLeft: 16,
                fontStyle: "italic",
                whiteSpace: "nowrap",
              }}
            >
              +{pendingCount} loading…
            </Text>
          )}
        </div>
      )}

      {/* ── Scanning empty state ── */}
      {phase === "scanning" && items.length === 0 && (
        <div className="cleaner-scanning">
          <Spin size="large" />
          <Text style={{ color: "#64748b", marginTop: 12 }}>Scanning directory…</Text>
        </div>
      )}

      {/* ── Virtual table (fills remaining height) ── */}
      {showResults && (
        <div className="cleaner-results">
          <ScanResultsList
            items={items}
            onSelectionChange={handleSelectionChange}
          />
        </div>
      )}

      {/* ── Deleting ── */}
      {phase === "deleting" && (
        <div className="cleaner-scanning">
          <Spin size="large" />
          <Text style={{ color: "#64748b", marginTop: 12 }}>
            Deleting {selectedItems.length} items…
          </Text>
        </div>
      )}

      {/* ── Done summary ── */}
      {phase === "done" && (
        <div className="cleaner-summary">
          <Result
            icon={failedCount === 0
              ? <CheckCircleOutlined style={{ color: "#22c55e" }} />
              : <WarningOutlined style={{ color: "#f59e0b" }} />}
            title={failedCount === 0 ? "Cleanup complete" : "Cleanup finished with errors"}
            subTitle={
              <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                <Text style={{ color: "#22c55e" }}>✓ {deletedCount} item{deletedCount !== 1 ? "s" : ""} deleted</Text>
                {failedCount > 0 && (
                  <Text style={{ color: "#ef4444" }}>✗ {failedCount} failed</Text>
                )}
              </div>
            }
            extra={[
              <Button key="rescan" type="primary" icon={<ReloadOutlined />} onClick={startScan}>
                Rescan
              </Button>,
              <Button key="reset" onClick={reset}>Close</Button>,
            ]}
          />
          {failedCount > 0 && (
            <div className="cleaner-summary__errors">
              {deleteResults.filter((r) => !r.success).map((r) => (
                <Alert
                  key={r.path}
                  type="error"
                  description={`${r.path.split("/").pop()}: ${r.note ?? "unknown error"}`}
                  style={{ marginBottom: 8 }}
                />
              ))}
            </div>
          )}
        </div>
      )}

      {/* ── Delete confirm modal ── */}
      <Modal
        open={deleteModal}
        title={
          <Space>
            <DeleteOutlined style={{ color: "#ef4444" }} />
            <span>Delete {selectedItems.length} item{selectedItems.length !== 1 ? "s" : ""}?</span>
          </Space>
        }
        onCancel={() => setDeleteModal(false)}
        footer={[
          <Button key="cancel" onClick={() => setDeleteModal(false)}>Cancel</Button>,
          <Button key="confirm" type="primary" danger icon={<DeleteOutlined />} onClick={handleDelete}>
            Delete permanently
          </Button>,
        ]}
      >
        <Alert
          type="warning"
          showIcon
          description={`${selectedItems.length} item${selectedItems.length !== 1 ? "s" : ""} will be permanently removed from disk. This cannot be undone.`}
          style={{ marginBottom: 0 }}
        />
      </Modal>
    </div>
  );
}
