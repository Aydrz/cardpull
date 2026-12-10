import { describe, expect, it } from "vitest";
import { formatBytes, formatDateId, formatEta } from "./format";

describe("format helpers", () => {
  it("formats byte sizes cleanly in Indonesian units", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1536)).toBe("1,5 KB");
    expect(formatBytes(2621440)).toBe("2,5 MB");
    expect(formatBytes(3_221_225_472)).toBe("3,00 GB");
  });

  it("formats ETA seconds into readable short labels", () => {
    expect(formatEta(null)).toBe("-");
    expect(formatEta(0)).toBe("Selesai");
    expect(formatEta(45)).toBe("45 dtk");
    expect(formatEta(125)).toBe("2 mnt 5 dtk");
  });

  it("formats YYYY-MM-DD dates into Indonesian short month format", () => {
    expect(formatDateId("2026-11-28")).toBe("28 Nov 2026");
    expect(formatDateId("2026-08-05")).toBe("5 Agu 2026");
  });
});
