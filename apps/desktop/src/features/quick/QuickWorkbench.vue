<script setup lang="ts">
import { computed } from "vue";
import Icon from "../../components/Icon.vue";
import OrbitalGauge from "../../components/OrbitalGauge.vue";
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
    <!-- IDLE: pure orb + one button -->
    <div v-if="sweep.quickPhase === 'idle'" class="quick-stage">
      <OrbitalGauge
        show-logo
        interactive
        :aria-label="t('quick.scanBtn')"
        @press="sweep.startQuickScan()"
      />
      <div class="quick-controls">
        <button type="button" class="btn btn-primary btn-lg btn-pill" @click="sweep.startQuickScan()">
          <span>{{ t("quick.scanBtn") }}</span>
        </button>
      </div>
    </div>

    <!-- SCANNING -->
    <div v-else-if="sweep.quickPhase === 'scanning'" class="quick-stage">
      <OrbitalGauge
        spinning
        :value="formatBytes(sweep.quickProgress?.totalBytes ?? 0)"
        :sub="t('quick.scanningKicker')"
      />
      <div class="quick-controls">
        <div style="width: 240px">
          <ProgressBar indeterminate />
        </div>
        <button type="button" class="btn btn-ghost btn-pill" @click="sweep.cancelActiveScan()">
          {{ t("app.cancel") }}
        </button>
      </div>
    </div>

    <!-- READY -->
    <div v-else-if="sweep.quickPhase === 'ready'" class="quick-stage">
      <template v-if="sweep.quickTotalBytes === 0">
        <OrbitalGauge
          tone="emerald"
          show-check
          interactive
          :progress="1"
          :aria-label="t('quick.rescan')"
          @press="sweep.startQuickScan()"
        />
        <div class="quick-controls">
          <span style="font-size: 14px; font-weight: 550; color: var(--text-secondary)">
            {{ t("quick.readyCleanTitle") }}
          </span>
          <button type="button" class="btn btn-pill" @click="sweep.startQuickScan()">
            <Icon name="refresh" :size="14" />
            <span>{{ t("quick.rescan") }}</span>
          </button>
        </div>
      </template>

      <template v-else>
        <OrbitalGauge
          interactive
          :progress="1"
          :value="formatBytes(sweep.quickTotalBytes)"
          :sub="t('quick.readyKicker')"
          :aria-label="t('quick.cleanBtn')"
          @press="sweep.startQuickClean()"
        />

        <!-- macOS Storage-style stacked horizontal bar -->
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

        <div class="quick-actions">
          <button type="button" class="btn btn-primary btn-lg btn-pill" @click="sweep.startQuickClean()">
            <span>{{ t("quick.cleanBtn") }}</span>
          </button>
        </div>
      </template>
    </div>

    <!-- CLEANING -->
    <div v-else-if="sweep.quickPhase === 'cleaning'" class="quick-stage">
      <OrbitalGauge
        tone="emerald"
        :progress="cleanPercent / 100"
        :value="formatBytes(sweep.cleanProgress?.reclaimedBytes ?? 0)"
        :sub="t('quick.cleaningKicker')"
      />
      <div class="quick-controls">
        <div style="width: 240px">
          <ProgressBar :percent="cleanPercent" />
        </div>
        <button type="button" class="btn btn-ghost btn-pill" @click="sweep.cancelActiveClean()">
          {{ t("app.cancel") }}
        </button>
      </div>
    </div>

    <!-- DONE -->
    <div v-else class="quick-stage">
      <OrbitalGauge
        tone="emerald"
        interactive
        :progress="1"
        :value="formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0)"
        :sub="t('quick.doneKicker')"
        :aria-label="t('quick.rescan')"
        @press="sweep.startQuickScan()"
      />

      <div class="stat-strip">
        <div class="stat-chip">
          <span class="badge-dot" style="background: var(--success)" />
          <span>{{ t("quick.statCleaned") }}</span>
          <strong>{{ sweep.lastCleanDone?.cleanedCount ?? 0 }}</strong>
        </div>
        <div v-if="(sweep.lastCleanDone?.skippedCount ?? 0) > 0" class="stat-chip">
          <span class="badge-dot" style="background: var(--warning)" />
          <span>{{ t("quick.statSkipped") }}</span>
          <strong>{{ sweep.lastCleanDone?.skippedCount ?? 0 }}</strong>
        </div>
        <div v-if="(sweep.lastCleanDone?.failedCount ?? 0) > 0" class="stat-chip">
          <span class="badge-dot" style="background: var(--danger)" />
          <span>{{ t("quick.statFailed") }}</span>
          <strong>{{ sweep.lastCleanDone?.failedCount ?? 0 }}</strong>
        </div>
      </div>

      <div class="quick-actions">
        <button type="button" class="btn btn-pill" @click="openSystemTrash">
          <Icon name="trash" :size="14" />
          <span>{{ t("quick.openTrash") }}</span>
        </button>
        <button type="button" class="btn btn-primary btn-pill" @click="sweep.startQuickScan()">
          <Icon name="refresh" :size="14" />
          <span>{{ t("quick.rescan") }}</span>
        </button>
      </div>
    </div>
  </main>
</template>
