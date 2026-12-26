import { describe, expect, it } from "vitest";
import { formatBytes, formatDate, shortenPath } from "./format";

describe("format utilities", () => {
  it("formats byte sizes cleanly", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(-5)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1024)).toBe("1.0 KB");
    expect(formatBytes(15 * 1024 * 1024)).toBe("15.0 MB");
    expect(formatBytes(250 * 1024 * 1024)).toBe("250 MB");
  });

  it("formats dates and handles zero", () => {
    expect(formatDate(0)).toBe("—");
    expect(formatDate(Date.UTC(2026, 0, 5, 12, 0))).toMatch(/^2026-01-0\d$/);
  });

  it("shortens long paths with ellipsis", () => {
    expect(shortenPath("/short/path", 40)).toBe("/short/path");
    const long = "/Users/alice/Library/Caches/com.example.VeryLongApplicationName/Sub/CacheData";
    const out = shortenPath(long, 32);
    expect(out.length).toBeLessThanOrEqual(32);
    expect(out).toContain("…");
  });
});
