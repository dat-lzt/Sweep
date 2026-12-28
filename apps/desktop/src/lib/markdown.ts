import { ALL_MODULES, type ScanReport } from "@sweep/contracts";
import { formatBytes } from "./format";

function escapeMdCell(value: string): string {
  return value.replace(/[\r\n]/g, " ").replace(/\|/g, "\\|");
}

function escapeMdCodeSpan(path: string): string {
  const sanitized = escapeMdCell(path);
  let maxRun = 0;
  let current = 0;
  for (const ch of sanitized) {
    if (ch === "`") {
      current += 1;
      if (current > maxRun) {
        maxRun = current;
      }
    } else {
      current = 0;
    }
  }
  const fence = "`".repeat(maxRun + 1);
  if (sanitized.startsWith("`") || sanitized.endsWith("`")) {
    return `${fence} ${sanitized} ${fence}`;
  }
  return `${fence}${sanitized}${fence}`;
}

export function formatScanReportMarkdown(
  report: ScanReport,
  describe?: (key: string) => string,
): string {
  const lines: string[] = [
    "# Sweep Scan Report",
    "",
    `- **Mode:** ${report.mode}`,
    `- **Version:** ${escapeMdCell(report.version)}`,
    `- **OS:** ${escapeMdCell(report.os)}`,
    `- **Generated At (ms):** ${report.generatedAtMs}`,
    "",
    "## Summary",
    "",
    "| Module | Items | Total Size | Selected Items | Selected Size |",
    "| --- | ---: | ---: | ---: | ---: |",
  ];

  for (const s of report.summaries) {
    lines.push(
      `| ${s.module} | ${s.itemCount} | ${formatBytes(s.totalBytes)} | ${s.selectedCount} | ${formatBytes(s.selectedBytes)} |`,
    );
  }

  lines.push("", "## Items", "");

  for (const moduleId of ALL_MODULES) {
    const moduleItems = report.items.filter((item) => item.module === moduleId);
    if (moduleItems.length === 0) continue;

    lines.push(
      `### ${moduleId}`,
      "",
      "| Path | Size | Risk | Lock | Description |",
      "| --- | ---: | --- | --- | --- |",
    );

    for (const item of moduleItems) {
      const lockParts = (item.lockedBy ?? []).map((app) => escapeMdCell(app));
      if (item.hasActiveSocket === true) {
        lockParts.push("active_socket");
      }
      const lock = lockParts.length === 0 ? "-" : lockParts.join(", ");
      const size =
        item.logicalSizeBytes != null && item.logicalSizeBytes !== item.sizeBytes
          ? `${formatBytes(item.sizeBytes)} (logical: ${formatBytes(item.logicalSizeBytes)})`
          : formatBytes(item.sizeBytes);
      const description = describe ? describe(item.descriptionKey) : item.descriptionKey;
      lines.push(
        `| ${escapeMdCodeSpan(item.path)} | ${size} | ${item.risk} | ${lock} | ${escapeMdCell(description)} |`,
      );
    }

    lines.push("");
  }

  lines.push(
    "## Privacy Note",
    "",
    "Sweep runs locally and offline. This report may contain local file paths; review before sharing it.",
    "",
  );

  return lines.join("\n");
}
