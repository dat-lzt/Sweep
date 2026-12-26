<script setup lang="ts">
import { computed } from "vue";
import markUrl from "../../assets/mark.png";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

const categoryColors: Record<string, string> = {
  browser_cache: "#6366f1",
  app_cache: "#38bdf8",
  system_cache: "#818cf8",
  logs: "#2fd492",
  crash_reports: "#f5a623",
  temp: "#a78bfa",
  custom_junk: "#fb7185",
};

function colorFor(category: string): string {
  return categoryColors[category] ?? "#6366f1";
}

const cleanPercent = computed(() => {
  if (!sweep.cleanProgress || sweep.cleanProgress.total <= 0) return 0;
  return (sweep.cleanProgress.completed / sweep.cleanProgress.total) * 100;
});

async function openSystemTrash(): Promise<void> {
  try {
    await api.openTrash();
  } catch {
    // Non-fatal in browser preview
  }
}
</script>

<template>
  <main class="quick-shell">
    <!-- IDLE: pure architectural mark + single crisp button -->
    <div v-if="sweep.quickPhase === 'idle'" class="quick-minimal">
      <img :src="markUrl" alt="Sweep" class="quick-emblem" />
      <h1 class="quick-wordmark">Sweep</h1>
      <button type="button" class="btn btn-primary btn-lg quick-cta" @click="sweep.startQuickScan()">
        <span>{{ t("quick.scanBtn") }}</span>
      </button>
    </div>

    <!-- SCANNING: giant tabular number + thin flat bar -->
    <div v-else-if="sweep.quickPhase === 'scanning'" class="quick-minimal">
      <div class="quick-metric">
        {{ formatBytes(sweep.quickProgress?.totalBytes ?? 0) }}
      </div>
      <div class="quick-bar">
        <ProgressBar indeterminate />
      </div>
      <button type="button" class="btn btn-ghost" @click="sweep.cancelActiveScan()">
        {{ t("app.cancel") }}
      </button>
    </div>

    <!-- READY -->
    <div v-else-if="sweep.quickPhase === 'ready'" class="quick-minimal">
      <template v-if="sweep.quickTotalBytes === 0">
        <div class="quick-clean-mark">
          <Icon name="check" :size="20" />
        </div>
        <div class="quick-clean-title">{{ t("quick.readyCleanTitle") }}</div>
        <button type="button" class="btn quick-cta-secondary" @click="sweep.startQuickScan()">
          <span>{{ t("quick.rescan") }}</span>
        </button>
      </template>

      <template v-else>
        <div class="quick-metric-wrap">
          <span class="quick-kicker">{{ t("quick.readyKicker") }}</span>
          <div class="quick-metric">{{ formatBytes(sweep.quickTotalBytes) }}</div>
        </div>

        <button type="button" class="storage-bar-wrap" @click="sweep.jumpToDeepJunk()">
          <div class="storage-track">
            <div
              v-for="cat in sweep.quickCategories"
              :key="cat.category"
              class="storage-seg"
              :style="{
                width: `${(cat.bytes / sweep.quickTotalBytes) * 100}%`,
                background: colorFor(cat.category),
              }"
            />
          </div>
          <div class="storage-legend">
            <span
              v-for="cat in sweep.quickCategories"
              :key="cat.category"
              class="storage-legend-item"
            >
              <span class="storage-dot" :style="{ background: colorFor(cat.category) }" />
              <span>{{ t(`quick.cat.${cat.category}`) }}</span>
              <span class="mono-num" style="color: var(--text-primary); font-weight: 550">
                {{ formatBytes(cat.bytes) }}
              </span>
            </span>
          </div>
        </button>

        <button type="button" class="btn btn-primary btn-lg quick-cta" @click="sweep.startQuickClean()">
          <span>{{ t("quick.cleanBtn") }}</span>
        </button>
      </template>
    </div>

    <!-- CLEANING -->
    <div v-else-if="sweep.quickPhase === 'cleaning'" class="quick-minimal">
      <div class="quick-metric-wrap">
        <span class="quick-kicker">{{ t("quick.cleaningKicker") }}</span>
        <div class="quick-metric">{{ formatBytes(sweep.cleanProgress?.reclaimedBytes ?? 0) }}</div>
      </div>
      <div class="quick-bar">
        <ProgressBar :percent="cleanPercent" />
      </div>
      <button type="button" class="btn btn-ghost" @click="sweep.cancelActiveClean()">
        {{ t("app.cancel") }}
      </button>
    </div>

    <!-- DONE -->
    <div v-else class="quick-minimal">
      <div class="quick-metric-wrap">
        <span class="quick-kicker" style="color: var(--success)">{{ t("quick.doneKicker") }}</span>
        <div class="quick-metric">{{ formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0) }}</div>
      </div>

      <div class="stat-strip">
        <span class="quick-stat-inline">
          {{ t("quick.statCleaned") }} <strong>{{ sweep.lastCleanDone?.cleanedCount ?? 0 }}</strong>
        </span>
        <span v-if="(sweep.lastCleanDone?.skippedCount ?? 0) > 0" class="quick-stat-inline">
          · {{ t("quick.statSkipped") }} <strong>{{ sweep.lastCleanDone?.skippedCount ?? 0 }}</strong>
        </span>
        <span v-if="(sweep.lastCleanDone?.failedCount ?? 0) > 0" class="quick-stat-inline">
          · {{ t("quick.statFailed") }} <strong>{{ sweep.lastCleanDone?.failedCount ?? 0 }}</strong>
        </span>
      </div>

      <div class="quick-actions">
        <button type="button" class="btn" @click="openSystemTrash">
          <Icon name="trash" :size="14" />
          <span>{{ t("quick.openTrash") }}</span>
        </button>
        <button type="button" class="btn btn-primary" @click="sweep.startQuickScan()">
          <span>{{ t("quick.rescan") }}</span>
        </button>
      </div>
    </div>
  </main>
</template>
