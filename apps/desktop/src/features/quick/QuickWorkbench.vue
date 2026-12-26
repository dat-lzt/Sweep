<script setup lang="ts">
import { computed } from "vue";
import Icon, { type IconName } from "../../components/Icon.vue";
import OrbitalGauge from "../../components/OrbitalGauge.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

const scopeItems = computed(() => [
  t("quick.scope.caches"),
  t("quick.scope.browser"),
  t("quick.scope.logs"),
  t("quick.scope.temp"),
]);

function categoryIcon(category: string): IconName {
  if (category === "browser_cache") return "layers";
  if (category === "logs" || category === "crash_reports") return "file";
  if (category === "temp") return "clock";
  return "spark";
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
    <!-- IDLE -->
    <div v-if="sweep.quickPhase === 'idle'" class="quick-stage">
      <OrbitalGauge icon="spark" :progress="0.72" />
      <div class="quick-hero">
        <h1>{{ t("quick.idleTitle") }}</h1>
        <p class="quick-subtitle">{{ t("quick.idleDesc") }}</p>
        <div class="scope-pills">
          <span v-for="item in scopeItems" :key="item" class="scope-pill">
            <span class="ok-icon"><Icon name="check" :size="12" /></span>
            <span>{{ item }}</span>
          </span>
        </div>
        <div class="quick-actions" style="margin-top: 10px">
          <button type="button" class="btn btn-primary btn-lg btn-pill" @click="sweep.startQuickScan()">
            <Icon name="zap" :size="15" />
            <span>{{ t("quick.scanBtn") }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- SCANNING -->
    <div v-else-if="sweep.quickPhase === 'scanning'" class="quick-stage">
      <OrbitalGauge
        spinning
        :kicker="t('quick.scanningKicker')"
        :value="formatBytes(sweep.quickProgress?.totalBytes ?? 0)"
      />
      <div class="quick-hero" style="width: 100%; max-width: 460px">
        <h1>{{ t("quick.scanningTitle") }}</h1>
        <p class="quick-subtitle mono-num">
          {{
            t("quick.scanningProgress", {
              paths: sweep.quickProgress?.scannedPaths ?? 0,
              items: sweep.quickProgress?.foundItems ?? 0,
            })
          }}
        </p>
        <div style="width: 100%; max-width: 340px">
          <ProgressBar indeterminate />
        </div>
        <p
          v-if="sweep.quickProgress?.currentPath"
          class="mono truncate"
          style="width: 100%; margin: 0; font-size: 11px; color: var(--text-muted)"
        >
          {{ sweep.quickProgress.currentPath }}
        </p>
        <div class="quick-actions" style="margin-top: 6px">
          <button type="button" class="btn btn-pill" @click="sweep.cancelActiveScan()">
            {{ t("app.cancel") }}
          </button>
        </div>
      </div>
    </div>

    <!-- READY -->
    <div v-else-if="sweep.quickPhase === 'ready'" class="quick-stage">
      <template v-if="sweep.quickTotalBytes === 0">
        <OrbitalGauge tone="emerald" icon="check" :progress="1" />
        <div class="quick-hero">
          <h1>{{ t("quick.readyCleanTitle") }}</h1>
          <p class="quick-subtitle">{{ t("quick.readyCleanDesc") }}</p>
          <div class="quick-actions" style="margin-top: 6px">
            <button type="button" class="btn btn-emerald btn-lg btn-pill" @click="sweep.startQuickScan()">
              <Icon name="refresh" :size="15" />
              <span>{{ t("quick.rescan") }}</span>
            </button>
          </div>
        </div>
      </template>

      <template v-else>
        <OrbitalGauge
          :progress="1"
          :kicker="t('quick.readyKicker')"
          :value="formatBytes(sweep.quickTotalBytes)"
        />
        <div class="quick-hero">
          <h1>{{ t("quick.readyTitle") }}</h1>
          <p class="quick-subtitle">{{ t("quick.readyDesc") }}</p>
        </div>

        <div class="cat-grid">
          <button
            v-for="(cat, idx) in sweep.quickCategories"
            :key="cat.category"
            type="button"
            class="cat-card"
            :style="{ animationDelay: `${idx * 45}ms` }"
            @click="sweep.jumpToDeepJunk()"
          >
            <div class="cat-card-top">
              <div class="cat-card-label">
                <span class="cat-icon">
                  <Icon :name="categoryIcon(cat.category)" :size="14" />
                </span>
                <span>{{ t(`quick.cat.${cat.category}`) }}</span>
              </div>
              <Icon name="arrowRight" :size="13" style="color: var(--text-muted)" />
            </div>
            <div class="cat-card-meta">
              <span class="cat-size">{{ formatBytes(cat.bytes) }}</span>
              <span class="cat-count mono-num">{{ t("quick.itemsUnit", { count: cat.count }) }}</span>
            </div>
            <ProgressBar
              :percent="sweep.quickTotalBytes > 0 ? (cat.bytes / sweep.quickTotalBytes) * 100 : 0"
            />
          </button>
        </div>

        <div class="quick-actions">
          <button type="button" class="btn btn-pill" @click="sweep.jumpToDeepJunk()">
            {{ t("quick.viewInDeep") }}
          </button>
          <button type="button" class="btn btn-primary btn-lg btn-pill" @click="sweep.startQuickClean()">
            <Icon name="spark" :size="15" />
            <span>{{ t("quick.cleanBtn", { size: formatBytes(sweep.quickTotalBytes) }) }}</span>
          </button>
        </div>
      </template>
    </div>

    <!-- CLEANING -->
    <div v-else-if="sweep.quickPhase === 'cleaning'" class="quick-stage">
      <OrbitalGauge
        tone="emerald"
        :progress="cleanPercent / 100"
        :kicker="t('quick.cleaningKicker')"
        :value="formatBytes(sweep.cleanProgress?.reclaimedBytes ?? 0)"
      />
      <div class="quick-hero" style="width: 100%; max-width: 420px">
        <h1>{{ t("quick.cleaningTitle") }}</h1>
        <p class="quick-subtitle mono-num">
          {{
            t("quick.cleaningProgress", {
              completed: sweep.cleanProgress?.completed ?? 0,
              total: sweep.cleanProgress?.total ?? sweep.quickItems.length,
            })
          }}
        </p>
        <div style="width: 100%; max-width: 340px">
          <ProgressBar :percent="cleanPercent" />
        </div>
        <div class="quick-actions" style="margin-top: 6px">
          <button type="button" class="btn btn-pill" @click="sweep.cancelActiveClean()">
            {{ t("app.cancel") }}
          </button>
        </div>
      </div>
    </div>

    <!-- DONE -->
    <div v-else class="quick-stage">
      <OrbitalGauge
        tone="emerald"
        :progress="1"
        :kicker="t('quick.doneKicker')"
        :value="formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0)"
      />
      <div class="quick-hero">
        <h1>{{ t("quick.doneTitle") }}</h1>
        <p class="quick-subtitle">
          {{
            sweep.lastCleanDone?.cancelled
              ? t("quick.doneCancelled", {
                  cleaned: sweep.lastCleanDone.cleanedCount,
                  size: formatBytes(sweep.lastCleanDone.reclaimedBytes),
                })
              : t("quick.doneDesc")
          }}
        </p>
      </div>

      <div class="stat-strip">
        <div class="stat-chip">
          <span class="badge-dot" style="background: var(--success)" />
          <span>{{ t("quick.statCleaned") }}</span>
          <strong>{{ sweep.lastCleanDone?.cleanedCount ?? 0 }}</strong>
        </div>
        <div class="stat-chip">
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
        <button type="button" class="btn btn-primary btn-lg btn-pill" @click="sweep.startQuickScan()">
          <Icon name="refresh" :size="15" />
          <span>{{ t("quick.rescan") }}</span>
        </button>
      </div>
    </div>
  </main>
</template>
