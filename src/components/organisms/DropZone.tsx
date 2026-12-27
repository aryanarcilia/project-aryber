import { useEffect, useRef, useState } from "react";
import { Alert, Button, Modal } from "antd";
import { ChevronRight, FolderOpen, Plus, FileSearch, ScanLine } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { isTauri } from "@tauri-apps/api/core";

interface Props {
  fileCount: number;
  loading: boolean;
  maxFiles: number;
  overview: boolean;
  onFiles: (paths: string[]) => void;
  onReview: () => void;
}

export function DropZone({ fileCount, loading, maxFiles, overview, onFiles, onReview }: Props) {
  const [dragging, setDragging] = useState(false);
  const [formats, setFormats] = useState(false);
  const [error, setError] = useState("");
  const onFilesRef = useRef(onFiles);
  useEffect(() => { onFilesRef.current = onFiles; }, [onFiles]);

  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    const listener = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (cancelled) return;
      setDragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop" && payload.paths.length) onFilesRef.current(payload.paths);
    }).catch(e => setError(String(e)));
    return () => {
      cancelled = true;
      void listener.then(stop => stop?.());
    };
  }, []);

  const browse = async () => {
    if (loading) return;
    if (!isTauri()) return setError("Open the Aryber desktop app to inspect files on your Mac.");
    try {
      setError("");
      const result = await open({ multiple: true });
      if (result) onFilesRef.current(Array.isArray(result) ? result : [result]);
    } catch (e) {
      setError(String(e));
    }
  };

  const compact = !overview && fileCount > 0;
  return (
    <section className={`panel drop-zone ${dragging ? "dragging" : ""} ${compact ? "compact" : ""}`}>
      <div className="section-head">
        <h2>Metadata Inspector</h2>
        {!compact && <span className="chip">{fileCount} / {maxFiles} files</span>}
      </div>
      {compact ? (
        <>
          <span>{fileCount} / {maxFiles} files</span>
          <Button icon={<Plus />} loading={loading} onClick={browse} disabled={fileCount >= maxFiles}>Add files</Button>
        </>
      ) : (
        <>
          <button className="drop-target" onClick={browse} disabled={loading || fileCount >= maxFiles}>
            <span className="folder-art"><ScanLine /></span>
            <strong>{dragging ? "Release to inspect" : fileCount ? `${fileCount} files in this batch` : "Drop files here"}</strong>
            <small>Images, videos, PDFs and Office documents</small>
          </button>
          <Button type="primary" size="large" block loading={loading} onClick={fileCount ? onReview : browse}
            icon={fileCount ? <FileSearch /> : <FolderOpen />}>
            {fileCount ? "Review files" : "Browse files"}
          </Button>
          <div className="zone-footer">
            <span>Up to {maxFiles} files</span>
            <button className="link" onClick={() => setFormats(true)}>Supported formats <ChevronRight /></button>
          </div>
        </>
      )}
      {error && <Alert type="info" title={error} closable onClose={() => setError("")} />}
      <Modal title="Supported formats" open={formats} onCancel={() => setFormats(false)} footer={null}>
        <div className="help">
          <h3>Images</h3><p>JPEG, PNG, WebP, HEIC and HEIF</p>
          <h3>Video</h3><p>MP4, MOV, M4V, WebM and MKV. WebM and MKV are read-only.</p>
          <h3>Documents</h3><p>PDF, DOCX, XLSX, PPTX, DOCM, XLSM and PPTM</p>
        </div>
      </Modal>
    </section>
  );
}
