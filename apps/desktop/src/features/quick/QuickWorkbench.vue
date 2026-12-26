<script setup lang="ts">
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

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
    <!-- Idle -->
    <section v-if="sweep.quickPhase === 'idle'" class="quick-card">
      <div class="quick-icon">
        <Icon name="spark" :size="24" />
      </div>
      <h1>{{ t("quick.idleTitle") }}</h1>
      <p class="quick-desc">{{ t("quick.idleDesc") }}</p>
      <div class="quick-actions">
        <button type="button" class="btn btn-primary btn-lg" @click="sweep.startQuickScan()">
          {{ t("quick.scanBtn") }}
        </button>
      </div>
    </section>

    <!-- Scanning -->
    <section v-else-if="sweep.quickPhase === 'scanning'" class="quick-card">
      <div class="quick-icon">
        <Icon name="spinner" :size="24" />
      </div>
      <h1>{{ t("quick.scanningTitle") }}</h1>
      <div class="quick-size">{{ formatBytes(sweep.quickProgress?.totalBytes ?? 0) }}</div>
      <div style="width: 100%">
        <ProgressBar indeterminate />
      </div>
      <p class="quick-desc mono-num">
        {{
          t("quick.scanningProgress", {
            paths: sweep.quickProgress?.scannedPaths ?? 0,
            items: sweep.quickProgress?.foundItems ?? 0,
          })
        }}
      </p>
      <p
        v-if="sweep.quickProgress?.currentPath"
        class="quick-desc mono truncate"
        style="width: 100%; font-size: 11px; color: var(--text-muted)"
      >
        {{ sweep.quickProgress.currentPath }}
      </p>
      <div class="quick-actions">
        <button type="button" class="btn" @click="sweep.cancelActiveScan()">
          {{ t("app.cancel") }}
        </button>
      </div>
    </section>

    <!-- Ready -->
    <section v-else-if="sweep.quickPhase === 'ready'" class="quick-card">
      <template v-if="sweep.quickTotalBytes === 0">
        <div class="quick-icon clean">
          <Icon name="check" :size="24" />
        </div>
        <h1>{{ t("quick.readyCleanTitle") }}</h1>
        <p class="quick-desc">{{ t("quick.readyCleanDesc") }}</p>
        <div class="quick-actions">
          <button type="button" class="btn btn-primary" @click="sweep.startQuickScan()">
            {{ t("quick.rescan") }}
          </button>
        </div>
      </template>
      <template v-else>
        <div class="quick-icon">
          <Icon name="spark" :size="24" />
        </div>
        <h1>{{ t("quick.readyTitle") }}</h1>
        <div class="quick-size">{{ formatBytes(sweep.quickTotalBytes) }}</div>
        <p class="quick-desc">{{ t("quick.readyDesc") }}</p>

        <div class="quick-summary-list">
          <button
            v-for="cat in sweep.quickCategories"
            :key="cat.category"
            type="button"
            class="quick-summary-row"
            @click="sweep.jumpToDeepJunk()"
          >
            <span>
              {{ t(`quick.cat.${cat.category}`) }}
              <span class="mono-num" style="color: var(--text-muted); margin-left: 6px">
                {{ cat.count }}
              </span>
            </span>
            <span class="mono-num" style="font-weight: 600">
              {{ formatBytes(cat.bytes) }}
            </span>
          </button>
        </div>

        <div class="quick-actions">
          <button type="button" class="btn" @click="sweep.jumpToDeepJunk()">
            {{ t("quick.viewInDeep") }}
          </button>
          <button type="button" class="btn btn-primary btn-lg" @click="sweep.startQuickClean()">
            {{ t("quick.cleanBtn", { size: formatBytes(sweep.quickTotalBytes) }) }}
          </button>
        </div>
      </template>
    </section>

    <!-- Cleaning -->
    <section v-else-if="sweep.quickPhase === 'cleaning'" class="quick-card">
      <div class="quick-icon">
        <Icon name="spinner" :size="24" />
      </div>
      <h1>{{ t("quick.cleaningTitle") }}</h1>
      <div class="quick-size">{{ formatBytes(sweep.cleanProgress?.reclaimedBytes ?? 0) }}</div>
      <div style="width: 100%">
        <ProgressBar
          :percent="
            sweep.cleanProgress && sweep.cleanProgress.total > 0
              ? (sweep.cleanProgress.completed / sweep.cleanProgress.total) * 100
              : 0
          "
        />
      </div>
      <p class="quick-desc mono-num">
        {{
          t("quick.cleaningProgress", {
            completed: sweep.cleanProgress?.completed ?? 0,
            total: sweep.cleanProgress?.total ?? sweep.quickItems.length,
          })
        }}
      </p>
      <div class="quick-actions">
        <button type="button" class="btn" @click="sweep.cancelActiveClean()">
          {{ t("app.cancel") }}
        </button>
      </div>
    </section>

    <!-- Done -->
    <section v-else class="quick-card">
      <div class="quick-icon clean">
        <Icon name="check" :size="24" />
      </div>
      <h1>{{ t("quick.doneTitle") }}</h1>
      <div class="quick-size">{{ formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0) }}</div>
      <p class="quick-desc">
        {{
          sweep.lastCleanDone?.cancelled
            ? t("quick.doneCancelled", {
                cleaned: sweep.lastCleanDone.cleanedCount,
                size: formatBytes(sweep.lastCleanDone.reclaimedBytes),
              })
            : t("quick.doneDesc", {
                size: formatBytes(sweep.lastCleanDone?.reclaimedBytes ?? 0),
                cleaned: sweep.lastCleanDone?.cleanedCount ?? 0,
                skipped: sweep.lastCleanDone?.skippedCount ?? 0,
                failed: sweep.lastCleanDone?.failedCount ?? 0,
              })
        }}
      </p>
      <div class="quick-actions">
        <button type="button" class="btn" @click="openSystemTrash">
          <Icon name="trash" :size="14" />
          {{ t("quick.openTrash") }}
        </button>
        <button type="button" class="btn btn-primary" @click="sweep.startQuickScan()">
          {{ t("quick.rescan") }}
        </button>
      </div>
    </section>
  </main>
</template>
