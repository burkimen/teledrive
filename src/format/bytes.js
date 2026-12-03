const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** Human readable byte size; the only place this formatting is written. */
export function formatBytes(bytes) {
  if (bytes === null || bytes === undefined || Number.isNaN(bytes)) return "—";
  if (bytes < 1024) return `${bytes} B`;
  const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), UNITS.length - 1);
  const value = bytes / Math.pow(1024, exponent);
  return `${value.toFixed(exponent >= 3 ? 2 : 1)} ${UNITS[exponent]}`;
}
