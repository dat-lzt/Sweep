import { describe, expect, it } from "vitest";
import type { ModuleSummary, ScanItem, ScanReport } from "@sweep/contracts";
import { formatScanReportMarkdown } from "./markdown";

function makeItem(overrides: Partial<ScanItem> = {}): ScanItem {
  return {
    id: "i1",
    module: "junk",
    category: "browser_cache",
    name: "Chrome Cache",
    path: "/Users/alice/Library/Caches/Google/Chrome",
    sizeBytes: 2048,
    modifiedMs: 1_700_000_000_000,
    risk: "safe",
    selected: true,
    isDir: true,
    isSymlink: false,
    descriptionKey: "desc.browserCache",
    logicalSizeBytes: 4096,
    lockedBy: ["Google Chrome"],
    hasActiveSocket: true,
    ...overrides,
  };
}

function makeReport(items: ScanItem[], summaries?: ModuleSummary[]): ScanReport {
  const defaultSummaries: ModuleSummary[] = summaries ?? [
    {
      module: "junk",
      itemCount: items.filter((i) => i.module === "junk").length,
      totalBytes: items
        .filter((i) => i.module === "junk")
        .reduce((sum, i) => sum + i.sizeBytes, 0),
      selectedCount: items.filter((i) => i.module === "junk" && i.selected).length,
      selectedBytes: items
        .filter((i) => i.module === "junk" && i.selected)
        .reduce((sum, i) => sum + i.sizeBytes, 0),
    },
  ];
  return {
    generatedAtMs: 1_700_000_000_000,
    mode: "deep",
    version: "0.1.0",
    os: "macos",
    summaries: defaultSummaries,
    items,
  };
}

describe("formatScanReportMarkdown", () => {
  it("renders summary table, module grouping, logical size, and lock/socket indicators", () => {
    const junkItem = makeItem();
    const aiItem = makeItem({
      id: "i2",
      module: "ai",
      category: "ai_temp",
      name: "Codex tmp",
      path: "/Users/alice/.codex/tmp/run.log",
      sizeBytes: 1024,
      logicalSizeBytes: 1024,
      risk: "caution",
      selected: false,
      lockedBy: [],
      hasActiveSocket: false,
      descriptionKey: "desc.aiTemp",
    });
    const socketOnlyItem = makeItem({
      id: "i3",
      module: "ai",
      path: "/Users/alice/.codex/ipc",
      sizeBytes: 512,
      logicalSizeBytes: null,
      lockedBy: [],
      hasActiveSocket: true,
      descriptionKey: "desc.aiTemp",
    });
    const report = makeReport([junkItem, aiItem, socketOnlyItem], [
      {
        module: "junk",
        itemCount: 1,
        totalBytes: 2048,
        selectedCount: 1,
        selectedBytes: 2048,
      },
      {
        module: "ai",
        itemCount: 2,
        totalBytes: 1536,
        selectedCount: 0,
        selectedBytes: 0,
      },
    ]);

    const md = formatScanReportMarkdown(report);
    expect(md.startsWith("# Sweep Scan Report\n")).toBe(true);
    expect(md).toContain("- **Mode:** deep");
    expect(md).toContain("- **Version:** 0.1.0");
    expect(md).toContain("- **OS:** macos");
    expect(md).toContain("- **Generated At (ms):** 1700000000000");
    expect(md).toContain("| junk | 1 | 2.0 KB | 1 | 2.0 KB |");
    expect(md).toContain("| ai | 2 | 1.5 KB | 0 | 0 B |");
    expect(md).toContain("### junk");
    expect(md).toContain("### ai");
    expect(md).not.toContain("### dev");
    expect(md).toContain("2.0 KB (logical: 4.0 KB)");
    expect(md).toContain("1.0 KB |");
    expect(md).not.toContain("1.0 KB (logical:");
    expect(md).toContain("| Google Chrome, active_socket |");
    expect(md).toContain("| - |");
    expect(md).toContain("| active_socket |");
    expect(md).toContain("## Privacy Note");
    expect(md).toContain("locally and offline");
  });

  it("escapes backticks, pipes, and newlines in paths safely", () => {
    const weirdPath = "`/tmp/a`b``|c\nd\re`";
    const item = makeItem({
      path: weirdPath,
      lockedBy: ["App|One\nTwo"],
      hasActiveSocket: false,
      descriptionKey: "desc|weird\nkey",
    });
    const md = formatScanReportMarkdown(makeReport([item]));
    // Longest backtick run in weirdPath is 2 (``), so fence must be 3 (```),
    // with single-space padding because it starts and ends with a backtick.
    const expectedCodeSpan = "``` `/tmp/a`b``\\|c d e` ```";
    expect(md).toContain(`| ${expectedCodeSpan} |`);
    const itemLine = md.split("\n").find((line) => line.includes("`/tmp/a`b``"));
    expect(itemLine).toBeDefined();
    expect(itemLine).toContain("| App\\|One Two |");
    expect(itemLine).toContain("| desc\\|weird key |");
    expect(itemLine).not.toContain("\r");
    // Unescaped pipe count for a 5-column table line is 6.
    const unescapedPipes = itemLine!.match(/(?<!\\)\|/g) ?? [];
    expect(unescapedPipes).toHaveLength(6);
  });

  it("supports an optional describe callback for localized descriptions", () => {
    const item = makeItem({ descriptionKey: "desc.browserCache" });
    const md = formatScanReportMarkdown(makeReport([item]), (key) =>
      key === "desc.browserCache" ? "Browser cache | temp\nfiles" : key,
    );
    expect(md).toContain("| Browser cache \\| temp files |");
  });
});
