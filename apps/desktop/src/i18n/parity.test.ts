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

  it("contains every optimize task title_key and desc_key emitted by Rust", () => {
    const requiredKeys = [
      "optimize.taskDockRestart",
      "optimize.taskDescDockRestart",
      "optimize.taskFinderRefresh",
      "optimize.taskDescFinderRefresh",
      "optimize.taskFontCache",
      "optimize.taskDescFontCache",
      "optimize.taskIconCache",
      "optimize.taskDescIconCache",
      "optimize.taskAppNapAudit",
      "optimize.taskDescAppNapAudit",
      "optimize.taskSpotlightUser",
      "optimize.taskDescSpotlightUser",
      "optimize.taskDnsFlush",
      "optimize.taskDescDnsFlush",
      "optimize.taskExplorerRestart",
      "optimize.taskDescExplorerRestart",
      "optimize.taskThumbnailsClear",
      "optimize.taskDescThumbnailsClear",
      "optimize.skipPrivilege",
      "optimize.skipVpn",
      "optimize.skipAudio",
      "optimize.skipDisplay",
      "optimize.skipBluetooth",
    ];
    const zhSet = new Set(flatten(zhCN));
    const enSet = new Set(flatten(en));
    for (const key of requiredKeys) {
      expect(zhSet.has(key), `missing in zh-CN: ${key}`).toBe(true);
      expect(enSet.has(key), `missing in en: ${key}`).toBe(true);
    }
  });
});
