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

export type PageKey = "inspector" | "cleaner";

// ── Project Cleaner types ─────────────────────────────────────────────────

export interface CleanerFoundItem {
  /** Stable React key */
  id: string;
  path: string;
  relative_path: string;
  item_type: "dir" | "file";
  /** null while du is still running */
  size: string | null;
  selected: boolean;
}

export interface DeleteResultItem {
  path: string;
  success: boolean;
  note?: string;
}

export interface NavItem {
  key: PageKey;
  label: string;
  icon: React.ReactNode;
  description: string;
}
