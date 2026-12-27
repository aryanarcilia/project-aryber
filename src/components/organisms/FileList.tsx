import { Tooltip, Badge } from "antd";
import {
  LoadingOutlined,
  CheckCircleOutlined,
  ExclamationCircleOutlined,
  CloseOutlined,
} from "@ant-design/icons";
import { FileTypeBadge } from "../atoms/FileTypeBadge";
import type { FileEntry } from "../../types";

interface Props {
  files: FileEntry[];
  activeId: string | null;
  onSelect: (id: string) => void;
  onRemove: (id: string) => void;
}

export function FileList({ files, activeId, onSelect, onRemove }: Props) {
  if (files.length === 0) return null;

  return (
    <div className="file-list">
      {files.map((file) => (
        <div
          key={file.id}
          className={`file-list__item ${activeId === file.id ? "file-list__item--active" : ""} ${file.status === "error" ? "file-list__item--error" : ""}`}
        >
          <button className="file-list__select" aria-pressed={activeId === file.id}
            onClick={() => onSelect(file.id)}>
            <span className="file-list__status">
              <StatusIcon status={file.status} selectedCount={file.selected.size} />
            </span>

            <span className="file-list__info">
              <Tooltip title={file.path} placement="right">
                <span className="file-list__name">{file.name}</span>
              </Tooltip>
              {file.result && (
                <FileTypeBadge fileType={file.result.file_type} />
              )}
              {file.status === "error" && (
                <span className="file-list__error-text">{file.error}</span>
              )}
            </span>
          </button>
          <button
            aria-label={`Remove ${file.name} from list`}
            className="file-list__remove"
            onClick={(e) => { e.stopPropagation(); onRemove(file.id); }}
            title="Remove from list"
          >
            <CloseOutlined />
          </button>
        </div>
      ))}
    </div>
  );
}

function StatusIcon({ status, selectedCount }: { status: FileEntry["status"]; selectedCount: number }) {
  if (status === "loading") return <LoadingOutlined style={{ color: "var(--accent)", fontSize: 13 }} spin />;
  if (status === "error")   return <ExclamationCircleOutlined style={{ color: "var(--danger)", fontSize: 13 }} />;
  if (selectedCount > 0) {
    return (
      <Badge count={selectedCount} size="small" style={{ backgroundColor: "var(--accent)", color: "var(--panel)" }}>
        <CheckCircleOutlined style={{ color: "var(--success)", fontSize: 13 }} />
      </Badge>
    );
  }
  return <CheckCircleOutlined style={{ color: "var(--success)", fontSize: 13 }} />;
}
