import { lazy, Suspense, useState, useCallback, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Alert, message, Empty, Spin } from "antd";
import { DropZone } from "../components/organisms/DropZone";
import { FileList } from "../components/organisms/FileList";
import { useAppConfig } from "../hooks/useAppConfig";
import type { FileEntry, MetadataResult, ToolProps } from "../types";

const ActionToolbar = lazy(() => import("../components/organisms/ActionToolbar").then(m => ({ default: m.ActionToolbar })));

const MetadataPanel = lazy(() => import("../components/organisms/MetadataPanel").then(m => ({ default: m.MetadataPanel })));

function makeId() {
  return Math.random().toString(36).slice(2);
}

export function InspectorPage({ page, navigate, record }: ToolProps) {
  const config = useAppConfig();
  const { maxFilesPerBatch } = config.features;

  const [files, setFiles] = useState<FileEntry[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [messageApi, contextHolder] = message.useMessage();

  // Mirror of files state always readable synchronously — lets loadPaths compute
  // deduplication/limits without needing to call setFiles with an updater function
  // (which React StrictMode runs twice, causing duplicate toasts).
  const filesRef = useRef<FileEntry[]>([]);
  useEffect(() => { filesRef.current = files; }, [files]);

  const queue = useRef<FileEntry[]>([]);
  const inFlight = useRef(0);
  const requests = useRef(new Map<string, number>());

  const drain = useCallback(function runNext() {
    while (inFlight.current < 2 && queue.current.length) {
      const entry = queue.current.shift()!;
      const generation = requests.current.get(entry.id);
      if (generation === undefined) continue;
      inFlight.current++;
      const finish = (patch: Partial<FileEntry>) => {
        if (requests.current.get(entry.id) !== generation) return;
        setFiles(cur => cur.map(f => f.id === entry.id ? { ...f, ...patch } : f));
        record("inspector", patch.status === "ready" ? "Metadata inspected" : "Inspection failed", entry.name);
      };
      invoke<MetadataResult>("read_metadata", { path: entry.path })
        .then(result => finish({ status: "ready", result }))
        .catch(error => finish({ status: "error", error: String(error) }))
        .finally(() => { inFlight.current--; runNext(); });
    }
  }, [record]);

  // ── Loading ────────────────────────────────────────────────────────────

  const loadPaths = useCallback((paths: string[]) => {
    setGlobalError(null);

    // Compute everything from the ref BEFORE calling setFiles so that
    // messageApi is never called inside a state updater (which React StrictMode
    // invokes twice in development, causing duplicate toasts).
    const prev = filesRef.current;
    const existingPaths = new Set(prev.map((f) => f.path));

    const deduped = [...new Set(paths)].filter((p) => !existingPaths.has(p));
    const skipped = paths.length - deduped.length;
    const available = maxFilesPerBatch - prev.length;
    const incoming = available > 0 ? deduped.slice(0, available) : [];

    // ── Toasts (side effects — must be outside setFiles) ──
    if (skipped > 0) {
      messageApi.info(`${skipped} file${skipped !== 1 ? "s" : ""} already loaded — skipped.`);
    }
    if (deduped.length === 0) return;
    if (available <= 0) {
      messageApi.warning(`Limit reached: maximum ${maxFilesPerBatch} files per batch.`);
      return;
    }
    if (deduped.length > available) {
      messageApi.warning(`Only ${available} file${available !== 1 ? "s" : ""} added — limit is ${maxFilesPerBatch}.`);
    }
    if (incoming.length > 0) {
      messageApi.success(`${incoming.length} file${incoming.length !== 1 ? "s" : ""} added.`);
    }

    // ── Build entries ──
    const newEntries: FileEntry[] = incoming.map((p) => ({
      id: makeId(),
      path: p,
      name: p.split("/").pop() ?? p,
      status: "loading",
      result: null,
      selected: new Set(),
    }));

    // ── Pure state update — no side effects ──
    filesRef.current = [...prev, ...newEntries];
    setFiles(filesRef.current);
    setActiveId(cur => cur ?? newEntries[0].id);
    navigate("inspector");

    for (const entry of newEntries) requests.current.set(entry.id, 1);
    queue.current.push(...newEntries);
    drain();
  }, [maxFilesPerBatch, messageApi, navigate, drain]);

  // ── Refetch ────────────────────────────────────────────────────────────

  const refetchActive = async () => {
    const active = files.find((f) => f.id === activeId);
    if (!active || saving) return;
    const generation = (requests.current.get(active.id) ?? 0) + 1;
    requests.current.set(active.id, generation);
    setFiles((prev) =>
      prev.map((f) => f.id === active.id ? { ...f, status: "loading" } : f)
    );
    try {
      const result = await invoke<MetadataResult>("read_metadata", { path: active.path });
      if (requests.current.get(active.id) !== generation) return;
      setFiles((prev) =>
        prev.map((f) => f.id === active.id ? { ...f, status: "ready", result, selected: new Set() } : f)
      );
      messageApi.success("Metadata refreshed.");
    } catch (e) {
      if (requests.current.get(active.id) !== generation) return;
      setFiles((prev) =>
        prev.map((f) => f.id === active.id ? { ...f, status: "error", error: String(e) } : f)
      );
    }
  };

  // ── Field selection ────────────────────────────────────────────────────

  const updateEntry = (id: string, updater: (e: FileEntry) => FileEntry) => {
    setFiles((prev) => prev.map((f) => (f.id === id ? updater(f) : f)));
  };

  const toggleField = (id: string, key: string) => {
    updateEntry(id, (f) => {
      const next = new Set(f.selected);
      if (next.has(key)) {
        next.delete(key);
      } else {
        next.add(key);
      }
      return { ...f, selected: next };
    });
  };

  const toggleCategory = (id: string, category: string) => {
    updateEntry(id, (f) => {
      const catFields = f.result?.fields.filter((fld) => fld.category === category && fld.removable) ?? [];
      const next = new Set(f.selected);
      const allSelected = catFields.every((fld) => next.has(fld.key));
      catFields.forEach((fld) => {
        if (allSelected) {
          next.delete(fld.key);
        } else {
          next.add(fld.key);
        }
      });
      return { ...f, selected: next };
    });
  };

  const selectAll = (id: string) => {
    updateEntry(id, (f) => ({
      ...f,
      selected: new Set(f.result?.fields.filter((fld) => fld.removable).map((fld) => fld.key) ?? []),
    }));
  };

  const clearSelection = (id: string) => {
    updateEntry(id, (f) => ({ ...f, selected: new Set() }));
  };

  // ── Delete props ───────────────────────────────────────────────────────

  const handleDelete = async (overwrite: boolean) => {
    const active = files.find((f) => f.id === activeId);
    if (!active?.result || active.selected.size === 0) return;
    requests.current.set(active.id, (requests.current.get(active.id) ?? 0) + 1);
    setSaving(true);
    try {
      const outPath = await invoke<string>("remove_metadata_fields", {
        req: {
          file_path: active.result.file_path,
          keys: Array.from(active.selected),
          overwrite,
        },
      });
      messageApi.success(`Saved: ${outPath.split("/").pop()}`);
      record("inspector", "Metadata removed", outPath.split("/").pop() ?? outPath);
      // Reload the output file so the user can verify removal
      const result = await invoke<MetadataResult>("read_metadata", { path: outPath });
      updateEntry(active.id, (f) => ({
        ...f,
        path: outPath,
        name: outPath.split("/").pop() ?? outPath,
        result,
        selected: new Set(),
      }));
    } catch (e) {
      setGlobalError(String(e));
    } finally {
      setSaving(false);
    }
  };

  // ── Derived ────────────────────────────────────────────────────────────

  const active = files.find((f) => f.id === activeId) ?? null;
  const removableCount = active?.result?.fields.filter((f) => f.removable).length ?? 0;
  const isLoading = files.some((f) => f.status === "loading");

  const overview = page === "overview";
  if (!overview && page !== "inspector") return null;
  return (
    <div className={overview ? "inspector-preview" : "inspector-page"}>
      {contextHolder}

      <DropZone
        overview={overview}
        onReview={() => navigate("inspector")}
        fileCount={files.length}
        loading={isLoading}
        maxFiles={maxFilesPerBatch}
        onFiles={loadPaths}
      />

      {!overview && globalError && (
        <Alert
          type="error"
          title={globalError}
          closable
          onClose={() => setGlobalError(null)}
        />
      )}

      {!overview && files.length > 0 && (
        <div className="inspector-split">
          <div className="inspector-split__sidebar">
            <FileList
              files={files}
              activeId={activeId}
              onSelect={id => {
                setActiveId(id);
                const index = queue.current.findIndex(f => f.id === id);
                if (index > 0) queue.current.unshift(...queue.current.splice(index, 1));
              }}
              onRemove={(id) => {
                requests.current.delete(id);
                queue.current = queue.current.filter(f => f.id !== id);
                filesRef.current = filesRef.current.filter(f => f.id !== id);
                setFiles((prev) => prev.filter((f) => f.id !== id));
                setActiveId((cur) => {
                  if (cur !== id) return cur;
                  const remaining = files.filter((f) => f.id !== id);
                  return remaining[0]?.id ?? null;
                });
              }}
            />
          </div>

          <div className="inspector-split__main">
            {active?.status === "error" && (
              <Alert type="error" title={active.error} style={{ marginBottom: 12 }} />
            )}

            {active?.status === "ready" && active.result && (
              <Suspense fallback={<Spin />}>
                <ActionToolbar
                  totalRemovable={removableCount}
                  showExifWarning={active.result.fields.some(field =>
                    field.category.startsWith("EXIF") && active.selected.has(field.key)
                  )}
                  selectedCount={active.selected.size}
                  saving={saving}
                  fileType={active.result.file_type}
                  filePath={active.path}
                  onSelectAll={() => selectAll(active.id)}
                  onClear={() => clearSelection(active.id)}
                  onRefetch={refetchActive}
                  onDelete={handleDelete}
                />
                <MetadataPanel
                  fields={active.result.fields}
                  fileType={active.result.file_type}
                  selected={active.selected}
                  onToggle={(key) => toggleField(active.id, key)}
                  onToggleCategory={(cat) => toggleCategory(active.id, cat)}
                />
              </Suspense>
            )}

            {active?.status === "loading" && (
              <Empty description="Loading metadata…" image={Empty.PRESENTED_IMAGE_SIMPLE} />
            )}

            {!active && (
              <Empty
                description="Select a file from the list"
                image={Empty.PRESENTED_IMAGE_SIMPLE}
              />
            )}
          </div>
        </div>
      )}
    </div>
  );
}
