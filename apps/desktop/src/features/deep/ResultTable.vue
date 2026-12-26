<script setup lang="ts">
import { computed } from "vue";
import type { ModuleId, ScanItem } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon, { type IconName } from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, formatDate, shortenPath } from "../../lib/format";
import { formatError } from "../../lib/errors";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

const moduleIconMap: Record<ModuleId, IconName> = {
  junk: "spark",
  trash: "trash",
  dev: "code",
  uninstall: "box",
  large: "drive",
  duplicates: "copy",
  hygiene: "link",
};

const activeIcon = computed<IconName>(() => moduleIconMap[sweep.activeModule]);

const totalFilteredBytes = computed(() =>
  sweep.filteredItems.reduce((a, b) => a + b.sizeBytes, 0),
);

const maxItemBytes = computed(() =>
  sweep.filteredItems.reduce((max, item) => Math.max(max, item.sizeBytes), 0),
);

function riskBadgeClass(risk: ScanItem["risk"]): string {
  if (risk === "safe") return "badge-success";
  if (risk === "caution") return "badge-warning";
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
</script>

<template>
  <!-- Module Hero Header -->
  <header class="module-header">
    <div class="module-header-left">
      <div class="module-hero-icon">
        <Icon :name="activeIcon" :size="18" />
      </div>
      <div style="min-width: 0">
        <h2>{{ t(`deep.modules.${sweep.activeModule}`) }}</h2>
        <p class="truncate">{{ t(`deep.moduleDesc.${sweep.activeModule}`) }}</p>
      </div>
    </div>

    <button
      v-if="
        !sweep.scanning &&
        (sweep.scannedModules.has(sweep.activeModule) || sweep.currentModuleItems.length > 0)
      "
      type="button"
      class="btn"
      :disabled="sweep.cleaning"
      @click="sweep.startDeepScan([sweep.activeModule])"
    >
      <Icon name="refresh" :size="13" />
      <span>{{ t("deep.actions.scanModule") }}</span>
    </button>
  </header>

  <!-- Main Table Card -->
  <div class="table-card">
    <div class="table-toolbar">
      <div class="search-wrap">
        <span class="search-icon"><Icon name="search" :size="13" /></span>
        <input
          v-model="sweep.filters.keyword"
          type="search"
          class="text-input"
          :placeholder="t('deep.rail.keywordPlaceholder')"
        />
      </div>

      <div class="toolbar-right">
        <span class="mono-num" style="font-size: 11.5px; color: var(--text-secondary)">
          {{
            t("deep.table.summary", {
              count: sweep.filteredItems.length,
              size: formatBytes(totalFilteredBytes),
            })
          }}
        </span>
        <button
          type="button"
          class="link-btn subtle"
          :disabled="!sweep.filteredItems.length"
          @click="sweep.selectAllVisible()"
        >
          {{ t("deep.actions.selectAll") }}
        </button>
        <button
          type="button"
          class="link-btn subtle"
          :disabled="!sweep.selectedCount"
          @click="sweep.deselectAllVisible()"
        >
          {{ t("deep.actions.deselectAll") }}
        </button>
      </div>
    </div>

    <div
      v-if="sweep.scanning && sweep.quickProgress?.module === sweep.activeModule"
      style="padding: 9px 12px; border-bottom: 1px solid var(--border)"
    >
      <ProgressBar indeterminate />
      <div class="mono truncate" style="font-size: 11px; color: var(--text-muted); margin-top: 5px">
        {{ sweep.quickProgress?.currentPath }}
      </div>
    </div>

    <EmptyState
      v-if="!sweep.scannedModules.has(sweep.activeModule) && !sweep.currentModuleItems.length"
      :title="t('deep.table.emptyTitle')"
      :description="t('deep.table.emptyDesc')"
      :icon="activeIcon"
    >
      <button
        type="button"
        class="btn btn-primary btn-pill"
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
            <th class="col-check"></th>
            <th>{{ t("deep.table.item") }}</th>
            <th class="col-risk">{{ t("deep.table.risk") }}</th>
            <th class="col-mtime">{{ t("deep.table.modified") }}</th>
            <th class="col-size">{{ t("deep.table.size") }}</th>
            <th class="col-actions">{{ t("deep.table.actions") }}</th>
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
                :disabled="isKeepDisabled(item) || sweep.cleaning"
                @change="sweep.toggleItem(item.id)"
              />
            </td>
            <td>
              <div style="display: flex; align-items: center; gap: 6px; min-width: 0">
                <span class="item-title truncate">{{ item.name }}</span>
                <span v-if="item.isKeepCandidate" class="badge badge-success">
                  {{ t("deep.table.keepBadge") }}
                </span>
                <span v-if="item.confidence === 'exact'" class="badge badge-info">
                  {{ t("deep.table.exactBadge") }}
                </span>
                <span v-else-if="item.confidence === 'fuzzy'" class="badge badge-warning">
                  {{ t("deep.table.fuzzyBadge") }}
                </span>
              </div>
              <div class="item-sub mono truncate" :title="item.path">
                {{ shortenPath(item.path, 60) }}
              </div>
              <div class="item-sub truncate" style="color: var(--text-secondary)">
                {{ t(item.descriptionKey) }}
                <template v-if="item.idleDays && item.idleDays > 0">
                  · {{ t("deep.table.idleDays", { days: item.idleDays }) }}
                </template>
              </div>
            </td>
            <td class="col-risk">
              <span class="badge" :class="riskBadgeClass(item.risk)">
                <span class="badge-dot" />
                {{ t(`deep.risk.${item.risk}`) }}
              </span>
            </td>
            <td class="col-mtime mono-num" style="font-size: 11px; color: var(--text-secondary)">
              {{ formatDate(item.modifiedMs) }}
            </td>
            <td class="col-size">
              <div class="size-cell">
                <span class="mono-num" style="font-size: 12px; font-weight: 600">
                  {{ formatBytes(item.sizeBytes) }}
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
                  class="btn btn-ghost btn-icon"
                  style="width: 26px; height: 26px"
                  :title="t('deep.actions.reveal')"
                  :aria-label="t('deep.actions.reveal')"
                  @click="reveal(item)"
                >
                  <Icon name="eye" :size="13" />
                </button>
                <button
                  v-if="item.module !== 'trash'"
                  type="button"
                  class="btn btn-ghost btn-icon"
                  style="width: 26px; height: 26px"
                  :title="t('deep.actions.whitelist')"
                  :aria-label="t('deep.actions.whitelist')"
                  @click="sweep.whitelistAndRemove(item)"
                >
                  <Icon name="ban" :size="13" />
                </button>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
