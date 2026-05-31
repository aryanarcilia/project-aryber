import { useState, useCallback, useRef, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Alert, message, Empty } from "antd";
import { DropZone } from "../components/organisms/DropZone";
import { FileList } from "../components/organisms/FileList";
import { MetadataPanel } from "../components/organisms/MetadataPanel";
import { ActionToolbar } from "../components/organisms/ActionToolbar";
import { useAppConfig } from "../hooks/useAppConfig";
import type { FileEntry, MetadataResult } from "../types";

function makeId() {
  return Math.random().toString(36).slice(2);
}

export function InspectorPage() {
  const config = useAppConfig();
  const { maxFilesPerBatch } = config.features;

  const [files, setFiles] = useState<FileEntry[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [globalError, setGlobalError] = useState<string | null>(null);
  const [messageApi, contextHolder] = message.useMessage();

  const loadingIds = useRef(new Set<string>());
  // Mirror of files state always readable synchronously — lets loadPaths compute
  // deduplication/limits without needing to call setFiles with an updater function
  // (which React StrictMode runs twice, causing duplicate toasts).
  const filesRef = useRef<FileEntry[]>([]);
  useEffect(() => { filesRef.current = files; }, [files]);

  // ── Loading ────────────────────────────────────────────────────────────

  const loadPaths = useCallback((paths: string[]) => {
    setGlobalError(null);

    // Compute everything from the ref BEFORE calling setFiles so that
    // messageApi is never called inside a state updater (which React StrictMode
    // invokes twice in development, causing duplicate toasts).
    const prev = filesRef.current;
    const existingPaths = new Set(prev.map((f) => f.path));
    const wasEmpty = prev.length === 0;

    const deduped = paths.filter((p) => !existingPaths.has(p));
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

    // ── Kick off async metadata reads ──
    newEntries.forEach((entry) => {
      loadingIds.current.add(entry.id);
      invoke<MetadataResult>("read_metadata", { path: entry.path })
        .then((result) => {
          setFiles((cur) => {
            const next = cur.map((f) => f.id === entry.id ? { ...f, status: "ready" as const, result } : f);
            filesRef.current = next;
            return next;
          });
          if (wasEmpty) setActiveId((cur) => cur ?? entry.id);
        })
        .catch((err) => {
          setFiles((cur) => {
            const next = cur.map((f) =>
              f.id === entry.id ? { ...f, status: "error" as const, error: String(err) } : f
            );
            filesRef.current = next;
            return next;
          });
          if (wasEmpty) setActiveId((cur) => cur ?? entry.id);
        })
        .finally(() => {
          loadingIds.current.delete(entry.id);
        });
    });
  }, [maxFilesPerBatch, messageApi]);

  // ── Refetch ────────────────────────────────────────────────────────────

  const refetchActive = async () => {
    const active = files.find((f) => f.id === activeId);
    if (!active) return;
    setFiles((prev) =>
      prev.map((f) => f.id === active.id ? { ...f, status: "loading" } : f)
    );
    try {
      const result = await invoke<MetadataResult>("read_metadata", { path: active.path });
      setFiles((prev) =>
        prev.map((f) => f.id === active.id ? { ...f, status: "ready", result, selected: new Set() } : f)
      );
      messageApi.success("Metadata refreshed.");
    } catch (e) {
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

  return (
    <div className="inspector-page">
      {contextHolder}

      <DropZone
        fileCount={files.length}
        loading={isLoading}
        maxFiles={maxFilesPerBatch}
        onFiles={loadPaths}
      />

      {globalError && (
        <Alert
          type="error"
          message={globalError}
          closable
          onClose={() => setGlobalError(null)}
        />
      )}

      {files.length > 0 && (
        <div className="inspector-split">
          <div className="inspector-split__sidebar">
            <FileList
              files={files}
              activeId={activeId}
              onSelect={setActiveId}
              onRemove={(id) => {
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
              <Alert type="error" message={active.error} style={{ marginBottom: 12 }} />
            )}

            {active?.status === "ready" && active.result && (
              <>
                <ActionToolbar
                  totalRemovable={removableCount}
                  selectedCount={active.selected.size}
                  saving={saving}
                  fileType={active.result.file_type}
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
              </>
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
