#!/usr/bin/env node
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const DIST_DIR = path.join(ROOT, "apps/desktop/dist");
const OUT_DIR = process.env.UI_SMOKE_OUT || path.join(ROOT, "tmp/ui-smoke");

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
  ".json": "application/json",
};

function findChrome() {
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ];
  return candidates.find((p) => fs.existsSync(p));
}

function startStaticServer() {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      if (urlPath === "/favicon.ico") {
        res.writeHead(204);
        res.end();
        return;
      }
      const rel = urlPath === "/" ? "/index.html" : urlPath;
      const target = path.join(DIST_DIR, rel);
      if (!target.startsWith(DIST_DIR) || !fs.existsSync(target) || fs.statSync(target).isDirectory()) {
        res.writeHead(404);
        res.end("Not found");
        return;
      }
      const ext = path.extname(target);
      res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
      fs.createReadStream(target).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, url: `http://127.0.0.1:${addr.port}/` });
    });
  });
}

function buildMockInitScript() {
  return `
    (() => {
      const listeners = new Map();
      const callbacks = new Map();
      let cbSeq = 1;
      let listenerSeq = 1;
      const now = Date.now();

      let currentSettings = {
        schemaVersion: 1,
        lastMode: "quick",
        appearance: "dark",
        language: "zh-CN",
        defaultDeleteStrategy: "trash",
        defaultKeepStrategy: "oldest",
        largeFileMinMb: 100,
        oldFileMinDays: 90,
        devRoots: [],
        scanRoots: [],
        customJunkDirs: [],
        whitelist: [],
        debugLog: false,
        trayEnabled: false,
        trayShowMetrics: false,
        trayHideDockIcon: false,
        trafficTrackingEnabled: false,
        updatesNetworkEnabled: false,
        selfUpdateCheckEnabled: false,
        ignoredUpdates: [],
      };

      const GB = 1024 * 1024 * 1024;
      const MB = 1024 * 1024;

      const junkItems = [
        {
          id: "junk-lark",
          module: "junk",
          category: "app_cache",
          name: "User Caches · LarkShell",
          path: "/Users/demo/Library/Caches/LarkShell",
          sizeBytes: Math.round(3.4 * GB),
          logicalSizeBytes: Math.round(3.2 * GB),
          modifiedMs: now - 3600_000,
          risk: "safe",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.appCache",
          lockedBy: ["Lark / Feishu"],
        },
        {
          id: "junk-chrome",
          module: "junk",
          category: "app_cache",
          name: "User Caches · Google · Chrome",
          path: "/Users/demo/Library/Caches/Google/Chrome",
          sizeBytes: Math.round(2.2 * GB),
          logicalSizeBytes: Math.round(1.9 * GB),
          modifiedMs: now - 7200_000,
          risk: "safe",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.appCache",
          lockedBy: ["Chrome"],
        },
        {
          id: "junk-drag",
          module: "junk",
          category: "app_staging_cache",
          name: "User Caches · com.apple.SwiftUI.Drag-FA5D3E8D",
          path: "/Users/demo/Library/Caches/com.apple.SwiftUI.Drag-FA5D3E8D",
          sizeBytes: 655 * MB,
          modifiedMs: now - 86400_000 * 18,
          risk: "caution",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.appStagingCache",
          lockedBy: [],
        },
        {
          id: "junk-antigravity",
          module: "junk",
          category: "app_updater_cache",
          name: "User Caches · com.google.antigravity",
          path: "/Users/demo/Library/Caches/com.google.antigravity",
          sizeBytes: 461 * MB,
          modifiedMs: now - 86400_000 * 4,
          risk: "caution",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.appUpdaterCache",
          lockedBy: ["Antigravity"],
        },
        {
          id: "junk-puccinialin",
          module: "junk",
          category: "toolchain_cache",
          name: "User Caches · puccinialin",
          path: "/Users/demo/Library/Caches/puccinialin",
          sizeBytes: 457 * MB,
          modifiedMs: now - 86400_000 * 120,
          risk: "caution",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.toolchainCache",
          lockedBy: [],
        },
        {
          id: "junk-safe",
          module: "junk",
          category: "app_cache",
          name: "User Caches · com.example.harmless",
          path: "/Users/demo/Library/Caches/com.example.harmless",
          sizeBytes: 120 * MB,
          modifiedMs: now - 86400_000 * 2,
          risk: "safe",
          selected: true,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.appCache",
          lockedBy: [],
        },
      ];

      const uninstallItems = [
        {
          id: "orphan-oldtool",
          module: "uninstall",
          category: "app_residual",
          name: "Saved Application State · com.removed.OldTool.savedState",
          path: "/Users/demo/Library/Saved Application State/com.removed.OldTool.savedState",
          sizeBytes: 180 * MB,
          modifiedMs: now - 86400_000 * 45,
          risk: "caution",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.orphanResidualExact",
          bundleId: "com.removed.OldTool.savedState",
          confidence: "exact",
          idleDays: 45,
          lockedBy: [],
        },
        {
          id: "orphan-fuzzy",
          module: "uninstall",
          category: "app_residual",
          name: "Application Support · RemovedStudio",
          path: "/Users/demo/Library/Application Support/RemovedStudio",
          sizeBytes: 320 * MB,
          modifiedMs: now - 86400_000 * 90,
          risk: "advanced",
          selected: false,
          isDir: true,
          isSymlink: false,
          descriptionKey: "desc.orphanResidualFuzzy",
          confidence: "fuzzy",
          idleDays: 90,
          lockedBy: [],
        },
      ];

      const appsFixtures = [
        {
          id: "app-1",
          name: "Visual Studio Code",
          bundleId: "com.microsoft.VSCode",
          version: "1.99.2",
          installPath: "/Applications/Visual Studio Code.app",
          sizeBytes: 620 * MB,
          isLowerBound: false,
          arch: "arm64",
          source: "user",
          isCli: false,
          installedMs: now - 86400_000 * 90,
          lastUsedMs: now - 3600_000 * 5,
          iconPath: null,
          residuals: [
            {
              id: "res-1",
              appId: "app-1",
              name: "VS Code Cache",
              path: "/Users/demo/Library/Caches/com.microsoft.VSCode",
              category: "cache",
              sizeBytes: 240 * MB,
              confidence: "exact",
              isPreference: false,
              selected: true,
            },
          ],
          relatedStartupIds: [],
          protectedReasonKey: null,
        },
        {
          id: "app-2",
          name: "Sublime Text",
          bundleId: "com.sublimetext.4",
          version: "4180",
          installPath: "/Applications/Sublime Text.app",
          sizeBytes: 124 * MB,
          isLowerBound: false,
          arch: "universal",
          source: "user",
          isCli: false,
          installedMs: now - 86400_000 * 365,
          lastUsedMs: now - 86400_000 * 180,
          iconPath: null,
          residuals: [],
          relatedStartupIds: [],
          protectedReasonKey: null,
        },
      ];

      const startupFixtures = [
        {
          id: "st-1",
          name: "com.demo.helper",
          appName: "Demo Helper",
          path: "/Users/demo/Library/LaunchAgents/com.demo.helper.plist",
          scope: "user",
          kind: "launchAgent",
          control: "controllable",
          enabled: true,
          orphaned: false,
          program: "/Applications/Demo.app/Contents/MacOS/DemoHelper",
          reasonKey: null,
        },
      ];

      const optimizeFixtures = [
        {
          id: "dock_restart",
          titleKey: "optimize.taskDockRestart",
          descKey: "optimize.taskDescDockRestart",
          category: "desktop",
          requiresPrivilege: false,
          skipReasonKey: null,
          selected: true,
        },
        {
          id: "dns_flush",
          titleKey: "optimize.taskDnsFlush",
          descKey: "optimize.taskDescDnsFlush",
          category: "network",
          requiresPrivilege: true,
          skipReasonKey: "optimize.skipPrivilege",
          selected: false,
        },
      ];

      const statusSnap = {
        timestampMs: now,
        uptimeSecs: 604800,
        chipName: "Apple M1 Pro",
        health: { score: 86, grade: "good", reasonKeys: [] },
        cpu: {
          usagePercent: 32.5,
          coreUsages: [45, 38, 29, 41, 18, 22, 35, 30, 12, 16],
          pCoreCount: 8,
          loadAvg1m: 2.8,
          loadAvg5m: 2.4,
          loadAvg15m: 2.1,
          tempC: 54,
          brand: "Apple M1 Pro",
        },
        gpu: { usagePercent: 18, name: "M1 Pro GPU", tempC: 49 },
        memory: {
          usedBytes: 18 * GB,
          totalBytes: 32 * GB,
          swapUsedBytes: 512 * MB,
          swapTotalBytes: 8 * GB,
          pressure: "normal",
        },
        battery: {
          percent: 94,
          charging: true,
          powerWatts: 42,
          cycleCount: 145,
          healthPercent: 88,
          timeRemainingMins: 180,
        },
        disks: [
          {
            mount: "/",
            usedBytes: 312 * GB,
            totalBytes: 494 * GB,
            readBytesPerSec: 12 * MB,
            writeBytesPerSec: 8 * MB,
            smartStatus: "Verified",
            tempC: 39,
          },
        ],
        network: {
          interfaceName: "en0",
          isWifi: true,
          rxBytesPerSec: 245 * 1024,
          txBytesPerSec: 68 * 1024,
          tracked7dBytes: null,
          tracked30dBytes: null,
        },
        fans: { rpm: [1513, 1480], maxRpm: 4500, percent: 34 },
        processCount: 164,
      };

      const processFixtures = [
        { pid: 1001, name: "Google Chrome", exePath: "/Applications/Google Chrome.app", memoryBytes: Math.round(4.2 * GB), cpuPercent: 12.4, energyImpact: 18, protected: false, isStaleDev: false, origin: "app" },
        { pid: 2002, name: "node", exePath: "/opt/homebrew/bin/node", memoryBytes: 680 * MB, cpuPercent: 4.1, energyImpact: 6, protected: false, isStaleDev: true, origin: "cli" },
      ];

      const diskRootNode = {
        id: "d-root",
        name: "Macintosh HD",
        path: "/",
        isDir: true,
        sizeBytes: 180 * GB,
        isLowerBound: true,
        fileKind: "other",
        itemCount: 4,
        children: [
          { id: "d-users", name: "Users/demo", path: "/Users/demo", isDir: true, sizeBytes: 118 * GB, isLowerBound: true, fileKind: "media", itemCount: 1200, children: [] },
          { id: "d-apps", name: "Applications", path: "/Applications", isDir: true, sizeBytes: 36 * GB, isLowerBound: false, fileKind: "app", itemCount: 61, children: [] },
          { id: "d-lib", name: "Library", path: "/Library", isDir: true, sizeBytes: 18 * GB, isLowerBound: true, fileKind: "other", itemCount: 450, children: [] },
          { id: "d-dev", name: "opt", path: "/opt", isDir: true, sizeBytes: 8 * GB, isLowerBound: false, fileKind: "devBuild", itemCount: 300, children: [] },
        ],
      };

      const capabilities = {
        permissions: { fullDiskAccess: "denied" },
        capabilities: [
          { id: "appUninstall", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "cliInventory", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "startupControl", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "diskTreemap", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "fullDiskAccess", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "appUpdates", supported: true, requiresPrivilege: false, requiresNetwork: true, helperInstalled: false },
          { id: "trayMonitor", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "optimizeBasic", supported: true, requiresPrivilege: false, requiresNetwork: false, helperInstalled: false },
          { id: "optimizePrivileged", supported: false, requiresPrivilege: true, requiresNetwork: false, helperInstalled: false, reasonKey: "capabilities.needsHelper" },
          { id: "fanControl", supported: false, requiresPrivilege: true, requiresNetwork: false, helperInstalled: false, reasonKey: "capabilities.needsHelper" },
          { id: "batteryLimit", supported: false, requiresPrivilege: true, requiresNetwork: false, helperInstalled: false, reasonKey: "capabilities.needsHelper" },
          { id: "finderCut", supported: false, requiresPrivilege: true, requiresNetwork: false, helperInstalled: false, reasonKey: "capabilities.needsHelper" },
          { id: "wifiLowLatency", supported: false, requiresPrivilege: true, requiresNetwork: false, helperInstalled: false, reasonKey: "capabilities.needsHelper" },
        ],
      };

      function emit(eventName, payload) {
        const list = listeners.get(eventName) || [];
        for (const item of list) {
          const cb = callbacks.get(item.handler);
          if (cb) cb({ event: eventName, id: item.id, payload });
        }
      }

      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener(eventName, id) {
          const list = listeners.get(eventName) || [];
          listeners.set(eventName, list.filter((x) => x.id !== id));
        },
      };

      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        convertFileSrc(p) { return p; },
        transformCallback(fn) {
          const id = cbSeq++;
          callbacks.set(id, fn);
          return id;
        },
        unregisterCallback(id) {
          callbacks.delete(id);
        },
        async invoke(cmd, args = {}) {
          if (cmd === "plugin:event|listen") {
            const id = listenerSeq++;
            const list = listeners.get(args.event) || [];
            list.push({ id, handler: args.handler });
            listeners.set(args.event, list);
            return id;
          }
          if (cmd === "plugin:event|unlisten") {
            const list = listeners.get(args.event) || [];
            listeners.set(args.event, list.filter((x) => x.id !== args.eventId));
            return null;
          }
          if (cmd === "load_settings") return structuredClone(currentSettings);
          if (cmd === "save_settings") {
            currentSettings = structuredClone(args.settings);
            return structuredClone(currentSettings);
          }
          if (cmd === "reset_settings") return structuredClone(currentSettings);
          if (cmd === "load_history") {
            return [
              {
                id: "hist-1",
                timestampMs: now - 86400_000,
                mode: "quick",
                strategy: "trash",
                cancelled: false,
                reclaimedBytes: Math.round(1.6 * GB),
                cleanedCount: 14,
                skippedCount: 2,
                failedCount: 0,
                items: [],
              },
            ];
          }
          if (cmd === "clear_history") return null;
          if (cmd === "get_capabilities") return capabilities;
          if (cmd === "system_info") {
            return {
              version: "0.1.0",
              os: "macos",
              arch: "aarch64",
              homeDir: "/Users/demo",
              defaultScanRoots: ["/Users/demo/Library/Caches"],
              defaultDevRoots: ["/Users/demo/Developer"],
              protectedSummary: ["Keychain", "SSH", "Browser passwords"],
            };
          }
          if (cmd === "scan_start") {
            const req = args.request;
            setTimeout(() => {
              if (req.mode === "quick") {
                const safeOnly = junkItems.filter((i) => i.risk === "safe" && (!i.lockedBy || i.lockedBy.length === 0));
                emit("sweep://scan-item-batch", { generationId: req.generationId, module: "junk", items: safeOnly });
                emit("sweep://scan-done", {
                  generationId: req.generationId,
                  mode: "quick",
                  cancelled: false,
                  durationMs: 42,
                  summaries: [{ module: "junk", itemCount: safeOnly.length, totalBytes: safeOnly.reduce((a, b) => a + b.sizeBytes, 0), selectedCount: safeOnly.length, selectedBytes: safeOnly.reduce((a, b) => a + b.sizeBytes, 0) }],
                });
              } else {
                const modules = req.modules || ["junk", "uninstall"];
                const summaries = [];
                if (modules.includes("junk")) {
                  emit("sweep://scan-item-batch", { generationId: req.generationId, module: "junk", items: junkItems });
                  summaries.push({ module: "junk", itemCount: junkItems.length, totalBytes: junkItems.reduce((a, b) => a + b.sizeBytes, 0), selectedCount: 1, selectedBytes: 120 * MB });
                }
                if (modules.includes("uninstall")) {
                  emit("sweep://scan-item-batch", { generationId: req.generationId, module: "uninstall", items: uninstallItems });
                  summaries.push({
                    module: "uninstall",
                    itemCount: uninstallItems.length,
                    totalBytes: uninstallItems.reduce((a, b) => a + b.sizeBytes, 0),
                    selectedCount: 0,
                    selectedBytes: 0,
                  });
                }
                emit("sweep://scan-done", {
                  generationId: req.generationId,
                  mode: "deep",
                  cancelled: false,
                  durationMs: 65,
                  summaries,
                });
              }
            }, 25);
            return { generationId: req.generationId };
          }
          if (cmd === "scan_cancel" || cmd === "clean_cancel" || cmd === "diskmap_scan_cancel" || cmd === "updates_cancel") return null;
          if (cmd === "apps_list") return appsFixtures;
          if (cmd === "apps_residuals") return appsFixtures[0].residuals;
          if (cmd === "startup_list") return startupFixtures;
          if (cmd === "optimize_list_tasks") return optimizeFixtures;
          if (cmd === "diskmap_scan_start") {
            const req = args.request;
            setTimeout(() => {
              emit("sweep://diskmap-done", {
                generationId: req.generationId,
                root: req.root || "/",
                cancelled: false,
                durationMs: 55,
                totalBytes: 180 * GB,
                diskUsedBytes: 312 * GB,
                diskTotalBytes: 494 * GB,
                isLowerBound: true,
                rootNode: diskRootNode,
                typeStats: [
                  { kind: "media", bytes: 118 * GB, count: 1200 },
                  { kind: "app", bytes: 36 * GB, count: 61 },
                  { kind: "devBuild", bytes: 8 * GB, count: 300 },
                ],
                growthDeltas: [],
              });
            }, 25);
            return { generationId: req.generationId };
          }
          if (cmd === "diskmap_largest_files") return [];
          if (cmd === "status_snapshot") return statusSnap;
          if (cmd === "status_list_processes") return processFixtures;
          if (cmd === "status_list_stale_dev_processes") return [processFixtures[1]];
          if (cmd === "updates_check") {
            return {
              generationId: 1,
              checkedAtMs: now,
              entries: [],
              sourceErrors: [],
              selfUpdate: { enabled: false, checked: false, currentVersion: "0.1.0", latestVersion: null, hasUpdate: false, reasonKey: "updates.selfUpdateNotConfigured" },
            };
          }
          if (cmd === "utilities_get_keep_awake" || cmd === "utilities_set_keep_awake") {
            return { active: false, mode: "off", supported: true, reasonKey: null };
          }
          if (cmd === "utilities_list_volumes") {
            return [{ id: "disk4s1", name: "Backup SSD", deviceId: "/dev/disk4", mountPoint: "/Volumes/Backup SSD", totalBytes: 512 * GB, ejectable: true }];
          }
          if (cmd === "utilities_privacy_status") {
            return { cameraActive: false, microphoneActive: false, supported: true, reasonKey: null };
          }
          if (cmd === "utilities_eject_volume" || cmd === "utilities_toggle_tray_popover" || cmd === "open_system_settings" || cmd === "reveal_path" || cmd === "open_trash") return null;
          if (cmd === "tray_set_config") {
            currentSettings = { ...currentSettings, ...args.config };
            return structuredClone(currentSettings);
          }
          throw new Error("Unhandled mock invoke: " + cmd);
        },
      };
    })();
  `;
}

async function assertLayout(page, label) {
  const stats = await page.evaluate(() => {
    const doc = document.documentElement;
    const shell = document.querySelector(".shell");
    const topbar = document.querySelector(".topbar");
    const nav = document.querySelector(".topbar-nav-seg")?.getBoundingClientRect();
    const actions = document.querySelector(".topbar-actions")?.getBoundingClientRect();
    const topbarOverlap = Boolean(nav && actions && nav.right > actions.left + 1);
    const subbar = document.querySelector(".deep-subbar")?.getBoundingClientRect();
    const deepBody = document.querySelector(".deep-body")?.getBoundingClientRect();
    const subbarAboveBody = !subbar || !deepBody || subbar.bottom <= deepBody.top + 2;
    const filterBtn = document.querySelector(".w4-filter-icon-btn")?.getBoundingClientRect();
    const toolbar = document.querySelector(".deep-toolbar")?.getBoundingClientRect();
    const filterClipped = Boolean(
      filterBtn && toolbar && (filterBtn.right > toolbar.right + 1 || filterBtn.width < 24 || filterBtn.height < 24),
    );
    const filterSvg = document.querySelector(".w4-filter-icon-btn svg")?.getBoundingClientRect();
    const filterSvgSquished = Boolean(filterSvg && (filterSvg.width < 13 || filterSvg.height < 13));
    return {
      overflowX: doc.scrollWidth > doc.clientWidth + 1,
      scrollW: doc.scrollWidth,
      clientW: doc.clientWidth,
      shellOverflowX: shell ? shell.scrollWidth > shell.clientWidth + 1 : false,
      topbarOverflowX: topbar ? topbar.scrollWidth > topbar.clientWidth + 1 : false,
      topbarOverlap,
      subbarAboveBody,
      filterClipped,
      filterSvgSquished,
    };
  });
  if (
    stats.overflowX ||
    stats.shellOverflowX ||
    stats.topbarOverflowX ||
    stats.topbarOverlap ||
    !stats.subbarAboveBody ||
    stats.filterClipped ||
    stats.filterSvgSquished
  ) {
    throw new Error(`Layout check failed at ${label}: ${JSON.stringify(stats)}`);
  }
}

async function main() {
  if (!fs.existsSync(path.join(DIST_DIR, "index.html"))) {
    throw new Error("apps/desktop/dist missing; run `pnpm build` first.");
  }
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const executablePath = findChrome();
  const { server, url } = await startStaticServer();
  const launchOpts = executablePath ? { executablePath, headless: true } : { channel: "chrome", headless: true };
  const browser = await chromium.launch(launchOpts);
  const errors = [];

  try {
    const context = await browser.newContext({ viewport: { width: 1080, height: 720 }, deviceScaleFactor: 1 });
    await context.addInitScript(buildMockInitScript());
    const page = await context.newPage();
    page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
    page.on("console", (msg) => {
      if (msg.type() === "error") errors.push(`console.error: ${msg.text()}`);
    });

    // W1 Quick Clean Idle (Dark 1080x720 + 860x580)
    await page.goto(url, { waitUntil: "networkidle" });
    await page.waitForSelector(".dial-titanium-btn");
    await assertLayout(page, "W1-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w1-quick-dark-1080x720.png") });

    await page.setViewportSize({ width: 860, height: 580 });
    await page.waitForTimeout(120);
    await assertLayout(page, "W1-dark-860x580");
    await page.screenshot({ path: path.join(OUT_DIR, "w1-quick-dark-860x580.png") });
    await page.setViewportSize({ width: 1080, height: 720 });

    // W2 Quick Clean Ready
    await page.locator(".dial-titanium-btn").click();
    await page.waitForSelector(".breakdown-card");
    await page.waitForTimeout(150);
    await assertLayout(page, "W2-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w2-ready-dark-1080x720.png") });

    // W4 Deep Clean Workbench (Dark 1080x720 + 860x580)
    await page.getByRole("tab", { name: "深度清理" }).click();
    await page.waitForSelector(".deep-subbar");
    await page.getByRole("button", { name: "全量深度扫描" }).click();
    await page.waitForSelector(".w4-row, .result-row, .w4-list-scroll > *");
    await page.waitForTimeout(200);
    await assertLayout(page, "W4-dark-1080x720");
    const summaryText = await page.locator(".sidebar-summary-card").textContent();
    if (!summaryText?.includes("可审阅清理空间")) {
      throw new Error(`Expected sidebar label '可审阅清理空间', got: ${summaryText}`);
    }
    const navText = await page.locator(".sidebar-nav").textContent();
    if (!navText?.includes("应用残留") || navText?.includes("卸载与残留")) {
      throw new Error(`Expected renamed module '应用残留', got: ${navText}`);
    }
    if (!summaryText?.includes("7.7 GB")) {
      throw new Error(`Expected total to include orphan residuals (7.25 + 0.49 = 7.7 GB), got: ${summaryText}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w4-deep-dark-1080x720.png") });
    await page.locator(".sidebar-nav").getByRole("tab", { name: /应用残留/ }).click();
    await page.waitForTimeout(150);
    await assertLayout(page, "W4-orphans-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w4-orphans-dark-1080x720.png") });
    await page.locator(".sidebar-nav").getByRole("tab", { name: /垃圾与缓存/ }).click();
    await page.waitForTimeout(120);

    await page.setViewportSize({ width: 860, height: 580 });
    await page.waitForTimeout(150);
    await assertLayout(page, "W4-dark-860x580");
    const wrappedSizes = await page.evaluate(() => {
      const bad = [];
      for (const el of document.querySelectorAll(".size-logical")) {
        const range = document.createRange();
        range.selectNodeContents(el);
        if (range.getClientRects().length > 1) bad.push(el.textContent?.trim());
      }
      return bad;
    });
    if (wrappedSizes.length > 0) {
      throw new Error(`Logical size wrapped at 860x580: ${JSON.stringify(wrappedSizes)}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w4-deep-dark-860x580.png") });
    await page.setViewportSize({ width: 1080, height: 720 });

    // Switch to Light theme via topbar theme cycle button (dark -> light)
    await page.locator('.topbar-actions button[aria-label*="主题"]').click();
    await page.waitForTimeout(150);
    await assertLayout(page, "W4-light-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w4-deep-light-1080x720.png") });

    // Switch back to Dark for W8/W9/W10/W11 (light -> system -> dark)
    await page.locator('.topbar-actions button[aria-label*="主题"]').click();
    await page.locator('.topbar-actions button[aria-label*="主题"]').click();
    await page.waitForTimeout(120);

    // W8 Apps Workbench
    await page.locator(".topbar-nav-seg").getByRole("tab", { name: "软件" }).click();
    await page.waitForTimeout(550);
    await assertLayout(page, "W8-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w8-apps-dark-1080x720.png") });

    // W9 Optimize Workbench
    await page.locator(".topbar-nav-seg").getByRole("tab", { name: "优化" }).click();
    await page.waitForTimeout(550);
    await assertLayout(page, "W9-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w9-optimize-dark-1080x720.png") });

    // W10 DiskMap Workbench (populated treemap)
    await page.locator(".topbar-nav-seg").getByRole("tab", { name: "分析" }).click();
    await page.waitForTimeout(550);
    const scanBtn = page.getByRole("button", { name: "扫描空间" }).first();
    if (await scanBtn.isVisible()) {
      await scanBtn.click();
      await page.waitForTimeout(250);
    }
    await assertLayout(page, "W10-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w10-diskmap-dark-1080x720.png") });

    // W11 Status Workbench
    await page.locator(".topbar-nav-seg").getByRole("tab", { name: "状态" }).click();
    await page.waitForTimeout(550);
    await assertLayout(page, "W11-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w11-status-dark-1080x720.png") });

    // W15 Utilities Dialog
    await page.locator(".topbar-actions button").first().click();
    await page.waitForTimeout(150);
    await page.screenshot({ path: path.join(OUT_DIR, "w15-utilities-dark-1080x720.png") });
    await page.keyboard.press("Escape");

    // Dismiss FdaBanner and verify shell stays crisp
    const dismissBtn = page.locator(".fda-banner").getByRole("button", { name: "暂不提示" });
    if (await dismissBtn.isVisible()) {
      await dismissBtn.click();
      await page.waitForTimeout(120);
    }
    await assertLayout(page, "W11-dark-no-fda-banner");

    // W14 Tray Popover (360x520)
    const trayPage = await context.newPage();
    await trayPage.setViewportSize({ width: 360, height: 520 });
    trayPage.on("pageerror", (err) => errors.push(`tray pageerror: ${err.message}`));
    trayPage.on("console", (msg) => {
      if (msg.type() === "error") errors.push(`tray console.error: ${msg.text()}`);
    });
    await trayPage.goto(`${url}?view=tray`, { waitUntil: "networkidle" });
    await trayPage.waitForTimeout(250);
    const trayClip = await trayPage.evaluate(() => {
      const list = document.querySelector(".tray-utils-list");
      return list
        ? { scrollH: list.scrollHeight, clientH: list.clientHeight, clipped: list.scrollHeight > list.clientHeight + 1 }
        : { scrollH: 0, clientH: 0, clipped: false };
    });
    if (trayClip.clipped) {
      throw new Error(`Tray popover utilities clipped at 360x520: ${JSON.stringify(trayClip)}`);
    }
    await trayPage.screenshot({ path: path.join(OUT_DIR, "w14-tray-dark-360x520.png") });
    await trayPage.close();

    if (errors.length > 0) {
      throw new Error(`Console/page errors detected:\n${errors.join("\n")}`);
    }
    console.log(`UI smoke OK: all assertions passed. Screenshots saved to ${OUT_DIR}`);
  } finally {
    await browser.close();
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
