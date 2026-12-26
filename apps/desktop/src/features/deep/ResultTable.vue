<script setup lang="ts">
import type { ScanItem } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, formatDate, shortenPath } from "../../lib/format";
import { formatError } from "../../lib/errors";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();

function riskBadgeClass(risk: ScanItem["risk"]): string {
  if (risk === "safe") return "badge-success";
  if (risk === "caution") return "badge-warning";
  return "badge-danger";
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
  <div class="table-card">
    <div class="summary-strip">
      <span class="mono-num" style="color: var(--text-secondary)">
        {{
          t("deep.table.summary", {
            count: sweep.filteredItems.length,
            size: formatBytes(sweep.filteredItems.reduce((a, b) => a + b.sizeBytes, 0)),
            selected: sweep.selectedCount,
            selectedSize: formatBytes(sweep.selectedBytes),
          })
        }}
      </span>
      <div style="display: flex; gap: 6px">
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

    <div v-if="sweep.scanning && sweep.quickProgress?.module === sweep.activeModule" style="padding: 8px 12px; border-bottom: 1px solid var(--border)">
      <ProgressBar indeterminate />
      <div class="mono truncate" style="font-size: 11px; color: var(--text-muted); margin-top: 4px">
        {{ sweep.quickProgress?.currentPath }}
      </div>
    </div>

    <EmptyState
      v-if="!sweep.scannedModules.has(sweep.activeModule) && !sweep.currentModuleItems.length"
      :title="t('deep.table.emptyTitle')"
      :description="t('deep.table.emptyDesc')"
      icon="search"
    />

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
            :class="{ 'keep-row': item.isKeepCandidate }"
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
                {{ shortenPath(item.path, 70) }}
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
                {{ t(`deep.risk.${item.risk}`) }}
              </span>
            </td>
            <td class="col-mtime mono-num" style="font-size: 11px; color: var(--text-secondary)">
              {{ formatDate(item.modifiedMs) }}
            </td>
            <td class="col-size mono-num" style="font-weight: 600">
              {{ formatBytes(item.sizeBytes) }}
            </td>
            <td class="col-actions">
              <button
                type="button"
                class="link-btn subtle"
                @click="reveal(item)"
              >
                {{ t("deep.actions.reveal") }}
              </button>
              <button
                v-if="item.module !== 'trash'"
                type="button"
                class="link-btn"
                @click="sweep.whitelistAndRemove(item)"
              >
                {{ t("deep.actions.whitelist") }}
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>
