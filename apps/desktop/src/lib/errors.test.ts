import { describe, expect, it } from "vitest";
import { setLocale } from "../i18n";
import { formatError } from "./errors";

describe("error formatting", () => {
  it("maps structured SweepError codes in both languages", () => {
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
