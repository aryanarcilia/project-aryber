import { useEffect, useRef } from "react";
import { Typography, Spin } from "antd";
import { InboxOutlined } from "@ant-design/icons";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";

const { Text } = Typography;

interface Props {
  fileCount: number;
  loading: boolean;
  maxFiles: number;
  onFiles: (paths: string[]) => void;
}

export function DropZone({ fileCount, loading, maxFiles, onFiles }: Props) {
  const zoneRef = useRef<HTMLDivElement>(null);

  // Keep a stable ref to the latest onFiles so the listener never needs
  // to be re-registered when the parent re-renders with a new callback.
  const onFilesRef = useRef(onFiles);
  useEffect(() => { onFilesRef.current = onFiles; }, [onFiles]);

  // Register the Tauri drag-drop listener exactly once (empty deps).
  // Re-registering on every render was the cause of duplicate file entries:
  // the old listener wasn't always cleaned up before the new one fired.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    // StrictMode double-mounts: cleanup may run before the Promise resolves,
    // leaving unlisten undefined and the listener permanently registered.
    // The cancelled flag lets us call fn() immediately on resolution instead.
    let cancelled = false;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        const type = event.payload.type;
        if (type === "enter" || type === "over") {
          zoneRef.current?.classList.add("drop-zone--dragging");
        } else if (type === "leave") {
          zoneRef.current?.classList.remove("drop-zone--dragging");
        } else if (type === "drop") {
          zoneRef.current?.classList.remove("drop-zone--dragging");
          const paths: string[] = (event.payload as { paths: string[] }).paths ?? [];
          if (paths.length > 0) onFilesRef.current(paths);
        }
      })
      .then((fn) => {
        if (cancelled) {
          fn(); // cleanup already ran — unlisten immediately
        } else {
          unlisten = fn;
        }
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const handleClick = async () => {
    if (loading) return;
    const result = await open({ multiple: true });
    if (!result) return;
    const paths = Array.isArray(result) ? result : [result];
    if (paths.length > 0) onFilesRef.current(paths);
  };

  const hasFiles = fileCount > 0;

  return (
    <div
      ref={zoneRef}
      className={`drop-zone ${hasFiles ? "drop-zone--compact" : ""}`}
      onClick={handleClick}
    >
      {loading ? (
        <div className="drop-zone__loading">
          <Spin size="default" />
          <Text style={{ color: "#64748b", marginLeft: 10 }}>Reading metadata…</Text>
        </div>
      ) : hasFiles ? (
        <div className="drop-zone__loaded">
          <Text style={{ color: "#94a3b8", fontSize: 13 }}>
            <strong style={{ color: "#e2e8f0" }}>{fileCount}</strong>{" "}
            file{fileCount !== 1 ? "s" : ""} loaded
          </Text>
          <Text style={{ color: "#4a5568", fontSize: 12, marginLeft: "auto" }}>
            Drop or click to add more (limit: {maxFiles})
          </Text>
        </div>
      ) : (
        <div className="drop-zone__empty">
          <InboxOutlined style={{ fontSize: 44, color: "#3b82f6" }} />
          <Text style={{ color: "#94a3b8", fontSize: 15, marginTop: 10 }}>
            Drop files here or{" "}
            <Text style={{ color: "#3b82f6" }}>click to browse</Text>
          </Text>
          <Text style={{ color: "#4a5568", fontSize: 12, marginTop: 4 }}>
            Up to {maxFiles} files · Images · PDF · Video · Office docs
          </Text>
        </div>
      )}
    </div>
  );
}
