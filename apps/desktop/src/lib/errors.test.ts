import { describe, expect, it } from "vitest";
import type { ErrorCode } from "@sweep/contracts";
import { setLocale } from "../i18n";
import { formatError } from "./errors";

const ALL_ERROR_CODES: ErrorCode[] = [
  "INVALID_PATH",
  "PROTECTED_PATH",
  "WHITELISTED_PATH",
  "SYMLINK_BLOCKED",
  "NOT_FOUND",
  "PERMISSION_DENIED",
  "IN_USE",
  "TRASH_FAILED",
  "IO_ERROR",
  "CANCELLED",
  "DUPLICATE_KEEP_REQUIRED",
  "SETTINGS_INVALID",
  "EXPORT_FAILED",
];

describe("error formatting", () => {
  it("maps every structured SweepError code in both languages", () => {
    for (const lang of ["zh-CN", "en"] as const) {
      setLocale(lang);
      for (const code of ALL_ERROR_CODES) {
        const msg = formatError({ code, retryable: false });
        expect(msg, `${lang} missing ${code}`).not.toBe(`errors.${code}`);
        expect(msg.trim().length, `${lang} empty ${code}`).toBeGreaterThan(0);
      }
    }

    setLocale("zh-CN");
    expect(
      formatError({ code: "DUPLICATE_KEEP_REQUIRED", detail: "grp-1", retryable: false }),
    ).toContain("grp-1");

    setLocale("en");
    expect(formatError({ code: "PROTECTED_PATH", retryable: false })).toMatch(/protected/i);
  });

  it("handles generic Error instances", () => {
    expect(formatError(new Error("boom"))).toBe("boom");
  });
});
