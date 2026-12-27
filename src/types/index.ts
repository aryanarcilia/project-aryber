export interface MetadataField {
  key: string;
  value: string;
  category: string;
  removable: boolean;
}

export interface MetadataResult {
  file_path: string;
  file_type: string;
  fields: MetadataField[];
}

export interface RemoveRequest {
  file_path: string;
  keys: string[];
  overwrite: boolean;
}

export type FileStatus = "loading" | "ready" | "error";

export interface FileEntry {
  /** Unique stable id for React keys */
  id: string;
  path: string;
  name: string;
  status: FileStatus;
  result: MetadataResult | null;
  /** Per-file selected field keys */
  selected: Set<string>;
  error?: string;
}

export type PageKey = "overview" | "inspector" | "cleaner" | "display" | "fans" | "activity";

// ── Project Cleaner types ─────────────────────────────────────────────────

export interface ProcessOwner {
  pid: number;
  name: string;
  example: string;
}

export interface CleanerFoundItem {
  owners: ProcessOwner[];
  /** Index in the backend scan snapshot */
  id: number;
  path: string;
  relative_path: string;
  category: string;
  suggested: boolean;
  modified: number;
  item_type: "dir" | "file";
  /** Allocated bytes, null while pending, -1 if unavailable */
  size: number | null;
  selected: boolean;
}

export interface DeleteResultItem {
  path: string;
  success: boolean;
  note?: string;
}

export interface Activity {
  tool: "cleaner" | "inspector";
  title: string;
  detail: string;
  time: Date;
}

export interface ToolProps {
  page: PageKey;
  navigate: (page: PageKey) => void;
  record: (tool: Activity["tool"], title: string, detail: string) => void;
}
