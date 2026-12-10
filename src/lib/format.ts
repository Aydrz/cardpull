const MONTHS_ID = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "Mei",
  "Jun",
  "Jul",
  "Agu",
  "Sep",
  "Okt",
  "Nov",
  "Des",
];

function formatDecimalId(value: number, digits: number): string {
  return value.toFixed(digits).replace(".", ",");
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }
  const kb = 1024;
  const mb = kb * 1024;
  const gb = mb * 1024;

  if (bytes < kb) {
    return `${Math.round(bytes)} B`;
  }
  if (bytes < mb) {
    return `${formatDecimalId(bytes / kb, 1)} KB`;
  }
  if (bytes < gb) {
    return `${formatDecimalId(bytes / mb, 1)} MB`;
  }
  return `${formatDecimalId(bytes / gb, 2)} GB`;
}

export function formatEta(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) {
    return "-";
  }
  if (seconds === 0) {
    return "Selesai";
  }
  const rounded = Math.ceil(seconds);
  if (rounded < 60) {
    return `${rounded} dtk`;
  }
  const mins = Math.floor(rounded / 60);
  const secs = rounded % 60;
  if (mins < 60) {
    return secs > 0 ? `${mins} mnt ${secs} dtk` : `${mins} mnt`;
  }
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  return remMins > 0 ? `${hours} jam ${remMins} mnt` : `${hours} jam`;
}

export function formatDateId(isoDate: string): string {
  const parts = isoDate.split("-");
  if (parts.length !== 3) {
    return isoDate;
  }
  const year = Number(parts[0]);
  const monthIdx = Number(parts[1]) - 1;
  const day = Number(parts[2]);
  if (
    !Number.isInteger(year) ||
    !Number.isInteger(day) ||
    monthIdx < 0 ||
    monthIdx >= MONTHS_ID.length
  ) {
    return isoDate;
  }
  return `${day} ${MONTHS_ID[monthIdx]} ${year}`;
}

export function formatTimestampId(iso: string): string {
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) {
    return iso;
  }
  const day = dt.getDate();
  const mon = MONTHS_ID[dt.getMonth()];
  const year = dt.getFullYear();
  const hh = String(dt.getHours()).padStart(2, "0");
  const mm = String(dt.getMinutes()).padStart(2, "0");
  return `${day} ${mon} ${year}, ${hh}:${mm}`;
}

export function formatSpeedMb(mbPerSec: number): string {
  if (!Number.isFinite(mbPerSec) || mbPerSec <= 0) {
    return "0,0 MB/s";
  }
  return `${formatDecimalId(mbPerSec, 1)} MB/s`;
}
