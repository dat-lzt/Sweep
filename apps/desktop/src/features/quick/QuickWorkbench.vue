<script setup lang="ts">
import { computed } from "vue";
import scanDialImg from "../../assets/scan-dial-titanium.webp";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, formatDate, formatDateTime } from "../../lib/format";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

// Strictly dual cool accents + neutral cobalt-slate tones (zero yellow/red)
const categoryColors: Record<string, string> = {
  browser_cache: "var(--primary)",
  app_cache: "var(--secondary)",
  system_cache: "var(--tertiary)",
  logs: "var(--outline)",
  crash_reports: "var(--primary-container)",
  temp: "var(--secondary-text)",
  custom_junk: "var(--text-secondary)",
};

function colorFor(category: string): string {
  return categoryColors[category] ?? "var(--primary)";
}

const cleanPercent = computed(() => {
  if (!sweep.cleanProgress || sweep.cleanProgress.total <= 0) return 0;
  return (sweep.cleanProgress.completed / sweep.cleanProgress.total) * 100;
});

const latestHistory = computed(() => sweep.history[0] ?? null);

const doneTimestamp = computed(() => {
  const entry = latestHistory.value;
  return formatDateTime(entry?.timestampMs ?? Date.now());
});

const skippedSummaryText = computed(() => {
  const list = sweep.lastCleanDone?.skippedByApp;
  if (!list?.length) return "";
  const appList = list
    .map((s) => `${s.appName} (${formatBytes(s.totalBytes)}, ${s.itemCount})`)
    .join(" · ");
  return t("deep.toast.skippedByApp", { apps: appList });
});

async function openSystemTrash(): Promise<void> {
  try {
    await api.openTrash();
  } catch {
    // Non-fatal in browser preview
  }
}

function setMode(next: "quick" | "deep"): void {
  if (sweep.scanning || sweep.cleaning || sweep.mode === next) return;
  sweep.setMode(next);
}
</script>

<template>
  <main class="quick-shell">
    <div class="quick-subnav">
      <div class="seg seg-pill sub-pill" role="tablist" :aria-label="t('nav.clean')">
        <button
          type="button"
          role="tab"
          :aria-selected="sweep.mode === 'quick'"
          class="seg-btn"
          :class="{ active: sweep.mode === 'quick' }"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="setMode('quick')"
        >
          {{ t("app.modeQuick") }}
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="sweep.mode === 'deep'"
          class="seg-btn"
          :class="{ active: sweep.mode === 'deep' }"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="setMode('deep')"
        >
          {{ t("app.modeDeep") }}
        </button>
      </div>
    </div>

    <div class="quick-stage">
      <!-- W1 · IDLE: CNC Brushed Titanium Vernier Dial -->
      <div v-if="sweep.quickPhase === 'idle'" class="quick-center">
        <button
          type="button"
          class="dial-titanium-btn"
          :aria-label="t('quick.scanBtn')"
          @click="sweep.startQuickScan()"
        >
          <img
            :src="scanDialImg"
            alt=""
            aria-hidden="true"
            class="dial-titanium-img"
            draggable="false"
          />
          <span class="dial-titanium-label">{{ t("quick.scanBtn") }}</span>
        </button>
      </div>

      <!-- SCANNING: Spinning Calibration Arc + Tabular Live Discovery -->
      <div v-else-if="sweep.quickPhase === 'scanning'" class="quick-center">
        <div class="dial-housing">
          <svg class="dial-arc-svg spinning" viewBox="0 0 224 224" fill="none" aria-hidden="true">
            <defs>
              <linearGradient id="sw-scan-arc" x1="20" y1="20" x2="204" y2="204" gradientUnits="userSpaceOnUse">
                <stop offset="0%" stop-color="var(--primary)" stop-opacity="0.85" />
                <stop offset="55%" stop-color="var(--secondary)" stop-opacity="0.55" />
                <stop offset="100%" stop-color="var(--primary)" stop-opacity="0.1" />
              </linearGradient>
            </defs>
            <circle cx="112" cy="112" r="108" stroke="url(#sw-scan-arc)" stroke-width="1.5" stroke-dasharray="72 24 12 24" />
          </svg>
          <div class="dial-bezel">
            <div class="dial-core" style="cursor: default">
              <span class="dial-core-metric">{{ formatBytes(sweep.quickProgress?.totalBytes ?? 0) }}</span>
              <span class="dial-core-sub">{{ t("quick.scanningTitle") }}</span>
            </div>
          </div>
        </div>

        <div style="width: 240px">
          <ProgressBar indeterminate />
        </div>

        <button type="button" class="btn" @click="sweep.cancelActiveScan()">
          {{ t("app.cancel") }}
        </button>
      </div>

      <!-- W2 · READY -->
      <div v-else-if="sweep.quickPhase === 'ready'" class="quick-center compact">
        <template v-if="sweep.quickTotalBytes === 0">
          <div class="check-badge">
            <Icon name="check" :size="26" />
          </div>
          <div class="hero-metric-wrap">
            <span class="hero-kicker">{{ t("quick.doneTitle") }}</span>
            <h1 class="hero-metric" style="font-size: 38px; margin: 0">{{ t("quick.readyCleanTitle") }}</h1>
          </div>
          <button type="button" class="btn btn-primary btn-lg" @click="sweep.startQuickScan()">
            {{ t("quick.rescan") }}
          </button>
        </template>

        <template v-else>
          <div class="hero-metric-wrap">
            <div class="hero-metric">{{ formatBytes(sweep.quickTotalBytes) }}</div>
            <span class="hero-sub">
              {{ t("quick.safeItems", { count: sweep.quickItems.length }) }}
            </span>
          </div>

          <button type="button" class="glass-panel breakdown-card" @click="sweep.jumpToDeepJunk()">
            <div class="breakdown-track">
              <div
                v-for="cat in sweep.quickCategories"
                :key="cat.category"
                class="breakdown-seg"
                :style="{
                  width: `${(cat.bytes / sweep.quickTotalBytes) * 100}%`,
                  background: colorFor(cat.category),
                }"
              />
            </div>
            <div class="breakdown-grid">
              <div
                v-for="cat in sweep.quickCategories.slice(0, 6)"
                :key="cat.category"
                class="breakdown-row"
              >
                <span class="breakdown-name truncate">
                  <span class="breakdown-dot" :style="{ background: colorFor(cat.category) }" />
                  <span class="truncate">{{ t(`quick.cat.${cat.category}`) }}</span>
                </span>
                <span class="breakdown-val">{{ formatBytes(cat.bytes) }}</span>
              </div>
            </div>
          </button>

          <div class="dial-actions-stack">
            <div class="dial-housing sm">
              <svg class="dial-arc-svg" viewBox="0 0 160 160" fill="none" aria-hidden="true">
                <defs>
                  <linearGradient id="sw-w2-arc" x1="16" y1="16" x2="144" y2="144" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="var(--primary)" stop-opacity="0.48" />
                    <stop offset="50%" stop-color="var(--secondary)" stop-opacity="0.34" />
                    <stop offset="100%" stop-color="var(--primary)" stop-opacity="0.12" />
                  </linearGradient>
                </defs>
                <circle cx="80" cy="80" r="76" stroke="url(#sw-w2-arc)" stroke-width="1" stroke-dasharray="24 12 4 12" />
              </svg>
              <div class="dial-bezel dial-breathe">
                <button
                  type="button"
                  class="dial-core sm"
                  :aria-label="t('quick.cleanBtn')"
                  @click="sweep.startQuickClean()"
                >
                  <span class="dial-core-label">{{ t("quick.cleanBtn") }}</span>
                </button>
              </div>
            </div>

            <button type="button" class="btn btn-sm" @click="sweep.jumpToDeepJunk()">
              <span>{{ t("quick.deepDetails") }}</span>
              <Icon name="arrowRight" :size="13" />
            </button>
          </div>
        </template>
      </div>

      <!-- CLEANING -->
      <div v-else-if="sweep.quickPhase === 'cleaning'" class="quick-center">
        <div class="hero-metric-wrap">
          <span class="hero-kicker">{{ t("quick.cleaningKicker") }}</span>
          <div class="hero-metric">{{ formatBytes(sweep.cleanProgress?.reclaimedBytes ?? 0) }}</div>
        </div>
        <div style="width: 280px">
          <ProgressBar :percent="cleanPercent" />
        </div>
        <button type="button" class="btn" @click="sweep.cancelActiveClean()">
          {{ t("app.cancel") }}
        </button>
      </div>

      <!-- W3 · DONE (Unified Obsidian Frosted Glass) -->
      <div v-else class="quick-center">
        <div class="check-badge">
          <Icon name="check" :size="26" />
        </div>

        <div class="hero-metric-wrap">
          <span class="hero-kicker">{{ t("quick.doneTitle") }}</span>
          <h1 class="hero-metric" style="margin: 0">
            {{ t("quick.doneReclaimed", { size: formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0) }) }}
          </h1>
        </div>

        <div
          class="glass-panel stat-capsule"
          :class="{ 'four-col': (sweep.lastCleanDone?.failedCount ?? 0) > 0 }"
        >
          <div class="stat-cell">
            <span class="stat-val">{{ t("quick.doneCountUnit", { count: sweep.lastCleanDone?.cleanedCount ?? 0 }) }}</span>
            <span class="stat-lbl">{{ t("quick.doneCleanedLabel") }}</span>
          </div>
          <div class="stat-cell">
            <span class="stat-val">{{ t("quick.doneCountUnit", { count: sweep.lastCleanDone?.skippedCount ?? 0 }) }}</span>
            <span class="stat-lbl">{{ t("quick.doneSkippedLabel") }}</span>
          </div>
          <div v-if="(sweep.lastCleanDone?.failedCount ?? 0) > 0" class="stat-cell">
            <span class="stat-val" style="color: var(--danger)">
              {{ t("quick.doneCountUnit", { count: sweep.lastCleanDone?.failedCount ?? 0 }) }}
            </span>
            <span class="stat-lbl">{{ t("quick.doneFailedLabel") }}</span>
          </div>
          <div class="stat-cell">
            <span class="stat-val">{{ t("quick.doneTrashTitle") }}</span>
            <span class="stat-lbl">{{ t("quick.doneTrashSub") }}</span>
          </div>
        </div>

        <p v-if="skippedSummaryText" class="quick-skipped-note mono-num" role="status">
          {{ skippedSummaryText }}
        </p>

        <div class="quick-actions">
          <button type="button" class="btn btn-lg" @click="openSystemTrash">
            <Icon name="trash" :size="15" />
            <span>{{ t("quick.openTrash") }}</span>
          </button>
          <button type="button" class="btn btn-primary btn-lg" @click="sweep.startQuickScan()">
            {{ t("quick.rescan") }}
          </button>
        </div>
      </div>
    </div>

    <!-- Minimal Contextual Glass Footer (40px) -->
    <footer
      v-if="sweep.quickPhase === 'idle' || sweep.quickPhase === 'scanning'"
      class="glass-footer quick-footer centered"
    >
      <span v-if="latestHistory">
        {{
          t("quick.lastCleaned", {
            date: formatDate(latestHistory.timestampMs),
            size: formatBytes(latestHistory.reclaimedBytes),
          })
        }}
      </span>
    </footer>
    <footer
      v-else-if="sweep.quickPhase === 'ready'"
      class="glass-footer quick-footer"
    >
      <span>{{ t("quick.trashActionHint") }}</span>
      <button type="button" class="link-btn subtle" @click="sweep.startQuickScan()">
        {{ t("deep.actions.rescan") }}
      </button>
    </footer>
    <footer
      v-else
      class="glass-footer quick-footer"
    >
      <span>{{ t("quick.doneTime", { time: doneTimestamp }) }}</span>
      <span>{{ t("quick.doneRecoverHint") }}</span>
    </footer>
  </main>
</template>
