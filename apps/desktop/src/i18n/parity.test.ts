import { describe, expect, it } from "vitest";
import zhCN from "./messages/zh-CN.json";
import en from "./messages/en.json";

function flatten(obj: Record<string, unknown>, prefix = ""): string[] {
  const keys: string[] = [];
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) {
      keys.push(...flatten(v as Record<string, unknown>, full));
    } else {
      keys.push(full);
    }
  }
  return keys.sort();
}

describe("i18n message parity", () => {
  it("has identical key sets in zh-CN and en", () => {
    expect(flatten(zhCN)).toEqual(flatten(en));
  });
});
