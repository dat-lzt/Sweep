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

const riskFilters: Array<{ value: "all" | RiskLevel; labelKey: string; cls: string }> = [
  { value: "all", labelKey: "deep.risk.all", cls: "chip-solid-all" },
  { value: "safe", labelKey: "deep.risk.safe", cls: "chip-solid-safe" },
  { value: "caution", labelKey: "deep.risk.caution", cls: "chip-solid-caution" },
  { value: "advanced", labelKey: "deep.risk.advanced", cls: "chip-solid-advanced" },
];

const keepOptions = computed<Array<{ value: KeepStrategy; label: string }>>(() => [
  { value: "oldest", label: t("deep.rail.keepOldest") },
  { value: "newest", label: t("deep.rail.keepNewest") },
  { value: "shallowest", label: t("deep.rail.keepShallowest") },
]);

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
  if (risk === "safe") return "badge-solid-safe";
  if (risk === "caution") return "badge-solid-caution";
  return "badge-solid-advanced";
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
</script>

<template>
  <!-- W4 Exact Single-Line Search, Colored Risk Pills & Strategy Segmented Pill -->
  <div class="deep-toolbar">
    <div class="deep-toolbar-left">
      <div class="search-wrap search-pill-wrap">
        <span class="search-icon"><Icon name="search" :size="14" /></span>
        <input
          v-model="sweep.filters.keyword"
          type="search"
          class="text-input search-pill-input"
          :placeholder="t('deep.rail.keywordPlaceholder')"
        />
      </div>

      <div class="chip-group w4-risk-group" role="group" :aria-label="t('deep.rail.riskLabel')">
        <button
          v-for="rf in riskFilters"
          :key="rf.value"
          type="button"
          class="w4-risk-pill"
          :class="[rf.cls, { active: sweep.filters.risk === rf.value, dimmed: sweep.filters.risk !== 'all' && sweep.filters.risk !== rf.value }]"
          :aria-pressed="sweep.filters.risk === rf.value"
          @click="sweep.filters.risk = rf.value"
        >
          {{ t(rf.labelKey) }}
        </button>
      </div>
    </div>

    <div class="deep-toolbar-right">
      <div
        v-if="sweep.activeModule !== 'trash'"
        class="seg seg-pill w4-strategy-seg"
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
          class="seg-btn strategy-danger-btn"
          :class="{ 'active-danger': sweep.deleteStrategy === 'permanent' }"
          :disabled="sweep.cleaning"
          @click="sweep.deleteStrategy = 'permanent'"
        >
          {{ t("deep.rail.strategyPermanentShort") }}
        </button>
      </div>

      <span class="w4-confirm-note">
        {{ t("deep.rail.confirmBadge") }}
      </span>

      <button
        type="button"
        class="btn btn-icon-plain w4-filter-icon-btn"
        :class="{ active: hasActiveDrawerFilters }"
        :title="t('deep.actions.filters')"
        :aria-label="t('deep.actions.filters')"
        @click="emit('open-filters')"
      >
        <Icon name="sliders" :size="15" />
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
    style="padding: 6px 20px; flex-shrink: 0"
  >
    <ProgressBar indeterminate />
    <div class="mono truncate" style="font-size: 11px; color: var(--text-muted); margin-top: 4px">
      {{ sweep.quickProgress?.currentPath }}
    </div>
  </div>

  <!-- W4 Borderless Card List (no thead, inline badges, selected glass strip vs bare keep row) -->
  <div class="table-stage">
    <div class="table-card">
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

      <div v-else class="w4-list-scroll" role="list">
        <div
          v-for="item in sweep.filteredItems"
          :key="item.id"
          role="listitem"
          class="w4-card-row"
          :class="{
            selected: item.selected && !item.isKeepCandidate,
            keep: item.isKeepCandidate,
          }"
        >
          <input
            type="checkbox"
            class="check-box w4-row-check"
            :checked="item.selected"
            :disabled="isRowDisabled(item) || sweep.cleaning"
            :aria-label="item.name"
            @change="sweep.toggleItem(item.id)"
          />

          <div class="w4-row-main">
            <div class="w4-row-title-line">
              <span class="item-title truncate">{{ item.name }}</span>
              <span v-if="item.isKeepCandidate" class="badge badge-solid-keep">
                {{ t("deep.table.keepBadge") }}
              </span>
              <span v-if="item.confidence === 'exact'" class="badge badge-solid-exact">
                {{ t("deep.table.exactBadge") }}
              </span>
              <span v-else-if="item.confidence === 'fuzzy'" class="badge badge-solid-caution">
                {{ t("deep.table.fuzzyBadge") }}
              </span>
              <span
                v-if="!item.isKeepCandidate"
                class="badge"
                :class="riskBadgeClass(item.risk)"
              >
                {{ t(`deep.risk.${item.risk}`) }}
              </span>
              <span v-if="item.readOnly" class="badge badge-solid-caution">
                {{ t("deep.table.readOnlyBadge") }}
              </span>
              <span
                v-if="item.lockedBy?.length"
                class="badge badge-solid-caution"
                :title="item.lockedBy.join(', ')"
              >
                {{ t("deep.table.lockedBadge") }}
              </span>
              <span
                v-if="item.hasActiveSocket"
                class="badge badge-solid-caution"
                :title="t('skip.activeSocket')"
              >
                {{ t("deep.table.activeSocketBadge") }}
              </span>
            </div>

            <div class="item-path-row">
              <span class="item-path truncate" :title="item.path">
                {{ shortenPath(item.path, 76) }}
              </span>
              <span
                v-if="item.logicalSizeBytes != null && item.logicalSizeBytes !== item.sizeBytes"
                class="size-logical mono-num"
              >
                · {{ t("deep.table.logicalSizeHint", { size: formatBytes(item.logicalSizeBytes) }) }}
              </span>
              <span
                v-if="item.lockedBy?.length"
                class="item-locked-app"
                :title="item.lockedBy.join(', ')"
              >
                · {{ item.lockedBy.join(", ") }}
              </span>
            </div>
          </div>

          <div class="w4-row-tail">
            <span class="w4-row-size mono-num">
              {{ formatBytes(item.sizeBytes) }}
            </span>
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
        </div>
      </div>
    </div>
  </div>
</template>
