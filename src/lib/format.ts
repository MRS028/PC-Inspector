const number = (value: number, digits: number) =>
  new Intl.NumberFormat("en-US", { maximumFractionDigits: digits }).format(value);

/** Memory and file sizes, 1024-based as Windows shows them. */
export function bytes(value: number): string {
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${number(value, value < 10 && i > 0 ? 1 : 0)} ${units[i] ?? ""}`;
}

/** Drive capacity and total writes, 1000-based as printed on the drive's label. */
export function decimalBytes(value: number): string {
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  let i = 0;
  while (value >= 1000 && i < units.length - 1) {
    value /= 1000;
    i++;
  }
  return `${number(value, i >= 4 ? 2 : 0)} ${units[i] ?? ""}`;
}

export const megahertz = (value: number) =>
  value >= 1000 ? `${number(value / 1000, 2)} GHz` : `${number(value, 0)} MHz`;
export const percent = (value: number, digits = 0) => `${number(value, digits)}%`;
export const celsius = (value: number) => `${number(value, 0)} °C`;
export const count = (value: number) => number(value, 0);
export const decimal = (value: number, digits = 1) => number(value, digits);

export function linkSpeed(bps: number): string {
  if (bps >= 1e9) return `${number(bps / 1e9, 1)} Gbps`;
  return `${number(bps / 1e6, 0)} Mbps`;
}

export function duration(seconds: number): string {
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (d > 0) return `${d} d ${h} h`;
  if (h > 0) return `${h} h ${m} min`;
  return `${m} min`;
}

export function dateTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });
}

export function date(iso: string): string {
  const value = new Date(iso);
  if (Number.isNaN(value.getTime())) return iso;
  return value.toLocaleDateString("en-GB", { dateStyle: "medium" });
}
