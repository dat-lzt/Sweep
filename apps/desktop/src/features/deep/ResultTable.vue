<script setup lang="ts">
import { computed } from "vue";
import type { KeepStrategy, ModuleId, RiskLevel, ScanItem } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon, { type IconName } from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, shortenPath } from "../../lib/format";
import { formatError } from "../../lib/errors";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const emit = defineEmits<{ (e: "open-filters"): void }>();

const sweep = useSweepStore();

const moduleIconMap: Record<ModuleId, IconName> = {
  junk: "spark",
  trash: "trash",
  dev: "terminal",
  uninstall: "uninstall",
  large: "archive",
  duplicates: "copy",
  hygiene: "hygiene",
  ai: "ai",
};

const activeIcon = computed<IconName>(() => moduleIconMap[sweep.activeModule]);

const riskFilters: Array<{ value: "all" | RiskLevel; labelKey: string; activeCls: string }> = [
  { value: "all", labelKey: "deep.risk.all", activeCls: "active-all" },
  { value: "safe", labelKey: "deep.risk.safe", activeCls: "active-safe" },
  { value: "caution", labelKey: "deep.risk.caution", activeCls: "active-caution" },
  { value: "advanced", labelKey: "deep.risk.advanced", activeCls: "active-advanced" },
];

const keepOptions = computed<Array<{ value: KeepStrategy; label: string }>>(() => [
  { value: "oldest", label: t("deep.rail.keepOldest") },
  { value: "newest", label: t("deep.rail.keepNewest") },
  { value: "shallowest", label: t("deep.rail.keepShallowest") },
]);

const maxItemBytes = computed(() =>
  sweep.filteredItems.reduce((max, item) => Math.max(max, item.sizeBytes), 0),
);

const selectableVisible = computed(() =>
  sweep.filteredItems.filter((item) => !isRowDisabled(item)),
);

const allVisibleSelected = computed(() => {
  if (!selectableVisible.value.length) return false;
  return selectableVisible.value.every((item) => item.selected);
});

const skippedSummaryText = computed(() => {
  const list = sweep.lastCleanDone?.skippedByApp;
  if (!list?.length) return "";
  const appList = list
    .map((s) => `${s.appName} (${formatBytes(s.totalBytes)}, ${s.itemCount})`)
    .join(" · ");
  return t("deep.toast.skippedByApp", { apps: appList });
});

const hasActiveDrawerFilters = computed(
  () => sweep.filters.minSizeMb > 0 || sweep.filters.minIdleDays > 0,
);

function riskBadgeClass(risk: ScanItem["risk"]): string {
  if (risk === "safe") return "badge-success";
  if (risk === "caution") return "badge-caution";
  return "badge-danger";
}

function sizeRatio(bytes: number): number {
  if (maxItemBytes.value <= 0 || bytes <= 0) return 0;
  return Math.max(6, (bytes / maxItemBytes.value) * 100);
}

async function reveal(item: ScanItem): Promise<void> {
  try {
    await api.revealPath(item.path);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

function isKeepDisabled(item: ScanItem): boolean {
  if (item.module !== "duplicates" || !item.groupId || item.selected) return false;
  const peers = sweep.itemsByModule.duplicates.filter((p) => p.groupId === item.groupId);
  return !peers.some((p) => p.id !== item.id && !p.selected);
}

function isRowDisabled(item: ScanItem): boolean {
  return isKeepDisabled(item) || sweep.isItemUnselectable(item);
}

function toggleSelectAll(): void {
  if (allVisibleSelected.value) {
    sweep.deselectAllVisible();
  } else {
    sweep.selectAllVisible();
  }
}
</script>

<template>
  <!-- W4 Single-Row Inline Toolbar -->
  <div class="deep-toolbar">
    <div class="deep-toolbar-left">
      <div class="search-wrap">
        <span class="search-icon"><Icon name="search" :size="14" /></span>
        <input
          v-model="sweep.filters.keyword"
          type="search"
          class="text-input"
          :placeholder="t('deep.rail.keywordPlaceholder')"
        />
      </div>

      <div class="chip-group" role="group" :aria-label="t('deep.rail.riskLabel')">
        <button
          v-for="rf in riskFilters"
          :key="rf.value"
          type="button"
          class="filter-chip"
          :class="sweep.filters.risk === rf.value ? rf.activeCls : ''"
          @click="sweep.filters.risk = rf.value"
        >
          {{ t(rf.labelKey) }}
        </button>
      </div>
    </div>

    <div class="deep-toolbar-right">
      <div
        v-if="sweep.activeModule !== 'trash'"
        class="seg"
        role="group"
        :aria-label="t('deep.rail.strategyTitle')"
      >
        <button
          type="button"
          class="seg-btn"
          :class="{ active: sweep.deleteStrategy === 'trash' }"
          :disabled="sweep.cleaning"
          @click="sweep.deleteStrategy = 'trash'"
        >
          {{ t("deep.rail.strategyTrashShort") }}
        </button>
        <button
          type="button"
          class="seg-btn"
          :class="{ 'active-danger': sweep.deleteStrategy === 'permanent' }"
          :disabled="sweep.cleaning"
          @click="sweep.deleteStrategy = 'permanent'"
        >
          {{ t("deep.rail.strategyPermanentShort") }}
        </button>
      </div>
      <span
        v-if="sweep.deleteStrategy === 'permanent' || sweep.activeModule === 'trash'"
        class="badge badge-danger"
      >
        {{ t("deep.rail.confirmBadge") }}
      </span>

      <button
        type="button"
        class="btn btn-sm"
        :class="{ 'btn-primary': hasActiveDrawerFilters }"
        :title="t('deep.actions.filters')"
        @click="emit('open-filters')"
      >
        <Icon name="sliders" :size="13" />
        <span>{{ t("deep.actions.filters") }}</span>
      </button>
    </div>
  </div>

  <!-- Contextual Safety / Duplicate Strategy Strip -->
  <div v-if="sweep.activeModule === 'duplicates'" class="context-strip">
    <div class="context-strip-controls">
      <span style="color: var(--text-secondary)">{{ t("deep.rail.keepStrategyLabel") }}</span>
      <div class="chip-group">
        <button
          v-for="opt in keepOptions"
          :key="opt.value"
          type="button"
          class="filter-chip"
          :class="{ 'active-all': sweep.filters.keepStrategy === opt.value }"
          @click="sweep.applyKeepStrategy(opt.value)"
        >
          {{ opt.label }}
        </button>
      </div>
    </div>
    <span class="context-strip-note">{{ t("deep.rail.dupNotice") }}</span>
  </div>
  <div v-else-if="sweep.activeModule === 'trash'" class="context-strip" style="color: var(--danger)">
    <span>{{ t("deep.rail.trashNotice") }}</span>
  </div>
  <div v-else-if="sweep.activeModule === 'uninstall'" class="context-strip" style="color: var(--tertiary)">
    <span>{{ t("deep.rail.uninstallNotice") }}</span>
  </div>

  <!-- Dismissible skippedByApp Summary Banner -->
  <div
    v-if="sweep.lastCleanDone?.skippedByApp?.length && !sweep.skippedSummaryDismissed"
    class="skipped-banner"
    role="status"
  >
    <div class="skipped-banner-content">
      <Icon name="warn" :size="13" style="flex-shrink: 0" />
      <span class="mono-num">{{ skippedSummaryText }}</span>
    </div>
    <button
      type="button"
      class="btn btn-icon-plain skipped-banner-close"
      :aria-label="t('app.close')"
      @click="sweep.dismissSkippedSummary()"
    >
      <Icon name="x" :size="12" />
    </button>
  </div>

  <!-- Inline Scan Progress -->
  <div
    v-if="sweep.scanning && sweep.quickProgress?.module === sweep.activeModule"
    style="padding: 9px 16px; border-bottom: 1px solid var(--border); flex-shrink: 0"
  >
    <ProgressBar indeterminate />
    <div class="mono truncate" style="font-size: 11px; color: var(--text-muted); margin-top: 5px">
      {{ sweep.quickProgress?.currentPath }}
    </div>
  </div>

  <!-- Main Glass Data Table -->
  <div class="table-stage">
    <div class="glass-panel table-card">
      <EmptyState
        v-if="!sweep.scannedModules.has(sweep.activeModule) && !sweep.currentModuleItems.length"
        :title="t('deep.table.emptyTitle')"
        :description="t('deep.table.emptyDesc')"
        :icon="activeIcon"
      >
        <button
          type="button"
          class="btn btn-primary"
          style="margin-top: 6px"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="sweep.startDeepScan([sweep.activeModule])"
        >
          <Icon name="search" :size="14" />
          <span>{{ t("deep.actions.scanModule") }}</span>
        </button>
      </EmptyState>

      <EmptyState
        v-else-if="!sweep.filteredItems.length"
        :title="t('deep.table.noMatchTitle')"
        :description="t('deep.table.noMatchDesc')"
        icon="shield"
      />

      <div v-else class="table-scroll">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" class="col-check">
                <input
                  type="checkbox"
                  class="check-box"
                  :checked="allVisibleSelected"
                  :disabled="!selectableVisible.length || sweep.cleaning"
                  :aria-label="t('deep.actions.selectAll')"
                  @change="toggleSelectAll"
                />
              </th>
              <th scope="col">{{ t("deep.table.item") }}</th>
              <th scope="col" class="col-risk">{{ t("deep.table.riskAndAttr") }}</th>
              <th scope="col" class="col-size">{{ t("deep.table.size") }}</th>
              <th scope="col" class="col-actions">{{ t("deep.table.actions") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="item in sweep.filteredItems"
              :key="item.id"
              :class="{
                'selected-row': item.selected && !item.isKeepCandidate,
                'keep-row': item.isKeepCandidate,
              }"
            >
              <td class="col-check">
                <input
                  type="checkbox"
                  class="check-box"
                  :checked="item.selected"
                  :disabled="isRowDisabled(item) || sweep.cleaning"
                  :aria-label="item.name"
                  @change="sweep.toggleItem(item.id)"
                />
              </td>
              <td>
                <div class="item-title truncate">{{ item.name }}</div>
                <div class="item-path-row">
                  <span class="item-path truncate" :title="item.path">
                    {{ shortenPath(item.path, 68) }}
                  </span>
                  <span
                    v-if="item.lockedBy?.length"
                    class="item-locked-app"
                    :title="item.lockedBy.join(', ')"
                  >
                    · {{ item.lockedBy.join(", ") }}
                  </span>
                </div>
              </td>
              <td class="col-risk">
                <div class="risk-badges">
                  <span v-if="item.isKeepCandidate" class="badge badge-caution">
                    {{ t("deep.table.keepBadge") }}
                  </span>
                  <span v-if="item.confidence === 'exact'" class="badge badge-success">
                    {{ t("deep.table.exactBadge") }}
                  </span>
                  <span v-else-if="item.confidence === 'fuzzy'" class="badge">
                    {{ t("deep.table.fuzzyBadge") }}
                  </span>
                  <span v-if="!item.isKeepCandidate" class="badge" :class="riskBadgeClass(item.risk)">
                    {{ t(`deep.risk.${item.risk}`) }}
                  </span>
                  <span v-if="item.readOnly" class="badge badge-caution">
                    {{ t("deep.table.readOnlyBadge") }}
                  </span>
                  <span
                    v-if="item.lockedBy?.length"
                    class="badge badge-caution"
                    :title="item.lockedBy.join(', ')"
                  >
                    {{ t("deep.table.lockedBadge") }}
                  </span>
                  <span
                    v-if="item.hasActiveSocket"
                    class="badge badge-caution"
                    :title="t('skip.activeSocket')"
                  >
                    {{ t("deep.table.activeSocketBadge") }}
                  </span>
                </div>
              </td>
              <td class="col-size">
                <div class="size-cell">
                  <span class="mono-num" style="font-size: 12.5px; color: var(--text-primary)">
                    {{ formatBytes(item.sizeBytes) }}
                  </span>
                  <span
                    v-if="item.logicalSizeBytes != null && item.logicalSizeBytes !== item.sizeBytes"
                    class="size-logical mono-num"
                  >
                    {{ t("deep.table.logicalSizeHint", { size: formatBytes(item.logicalSizeBytes) }) }}
                  </span>
                  <div v-if="item.sizeBytes > 0" class="size-bar">
                    <div
                      class="size-bar-fill"
                      :class="item.risk"
                      :style="{ width: `${sizeRatio(item.sizeBytes)}%` }"
                    />
                  </div>
                </div>
              </td>
              <td class="col-actions">
                <div class="row-actions">
                  <button
                    type="button"
                    class="row-text-btn"
                    :title="t('deep.actions.reveal')"
                    @click="reveal(item)"
                  >
                    {{ t("deep.actions.revealShort") }}
                  </button>
                  <button
                    v-if="item.module !== 'trash' && !item.readOnly"
                    type="button"
                    class="row-text-btn"
                    :title="t('deep.actions.whitelist')"
                    @click="sweep.whitelistAndRemove(item)"
                  >
                    {{ t("deep.actions.whitelistShort") }}
                  </button>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>
