/**
 * Parse a human-readable size string from `du -sh` into bytes.
 * Handles: "8.0K", "245M", "1.2G", "4.0T". Returns -1 for unknown/null.
 */
export function parseSize(size: string | null | undefined): number {
  if (!size || size === "?") return -1;
  const units: Record<string, number> = {
    K: 1024,
    M: 1024 ** 2,
    G: 1024 ** 3,
    T: 1024 ** 4,
  };
  const match = size.match(/^([\d.]+)([KMGT]?)$/i);
  if (!match) return -1;
  const num = parseFloat(match[1]);
  const unit = match[2].toUpperCase();
  return isNaN(num) ? -1 : num * (units[unit] ?? 1);
}

/**
 * Format raw bytes into a compact human-readable string.
 * Returns "—" when bytes <= 0 (unknown / all sizes still loading).
 */
export function formatBytes(bytes: number): string {
  if (bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex++;
  }
  return `${value.toFixed(value < 10 ? 1 : 0)} ${units[unitIndex]}`;
}
