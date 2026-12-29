<script setup lang="ts">
import { computed, onUnmounted } from "vue";
import type { ProcessSortKey } from "@sweep/contracts";
import Icon from "../../components/Icon.vue";
import { useStatusStore } from "../../stores/status";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const statusStore = useStatusStore();

let searchTimer: ReturnType<typeof setTimeout> | null = null;

const allEnergyNull = computed(() =>
  statusStore.processes.every((proc) => proc.energyImpact == null),
);

function onSearchInput(event: Event): void {
  statusStore.searchQuery = (event.target as HTMLInputElement).value;
  if (searchTimer !== null) clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    searchTimer = null;
    void statusStore.refreshProcesses();
  }, 180);
}

function sortArrow(key: ProcessSortKey): string {
  if (statusStore.sortKey !== key) return "";
  return statusStore.sortAsc ? "↑" : "↓";
}

onUnmounted(() => {
  if (searchTimer !== null) {
    clearTimeout(searchTimer);
    searchTimer = null;
  }
});
</script>

<template>
  <section class="glass-panel process-panel" :aria-label="t('status.processesTitle')">
    <div class="process-toolbar">
      <div class="process-title mono-num">
        {{ t("status.processCount", { count: statusStore.processes.length }) }}
      </div>
      <div class="search-wrap search-pill-wrap process-search-wrap">
        <span class="search-icon"><Icon name="search" :size="13" /></span>
        <input
          type="search"
          class="text-input search-pill-input"
          :value="statusStore.searchQuery"
          :placeholder="t('status.processSearch')"
          :aria-label="t('status.processSearch')"
          @input="onSearchInput"
        />
      </div>
    </div>

    <div class="process-table-wrap">
      <table class="process-table">
        <thead>
          <tr>
            <th class="col-name">
              <button
                type="button"
                class="sort-th-btn"
                @click="statusStore.setSort('name')"
              >
                <span>{{ t("status.colName") }}</span>
                <span v-if="sortArrow('name')" class="mono-num sort-arrow">{{ sortArrow("name") }}</span>
              </button>
            </th>
            <th class="col-num">
              <button
                type="button"
                class="sort-th-btn right"
                @click="statusStore.setSort('memory')"
              >
                <span v-if="sortArrow('memory')" class="mono-num sort-arrow">{{ sortArrow("memory") }}</span>
                <span>{{ t("status.colMemory") }}</span>
              </button>
            </th>
            <th class="col-cpu">
              <button
                type="button"
                class="sort-th-btn right"
                @click="statusStore.setSort('cpu')"
              >
                <span v-if="sortArrow('cpu')" class="mono-num sort-arrow">{{ sortArrow("cpu") }}</span>
                <span>% {{ t("status.colCpu") }}</span>
              </button>
            </th>
            <th class="col-energy">{{ t("status.colEnergy") }}</th>
            <th class="col-pid">
              <button
                type="button"
                class="sort-th-btn right"
                @click="statusStore.setSort('pid')"
              >
                <span v-if="sortArrow('pid')" class="mono-num sort-arrow">{{ sortArrow("pid") }}</span>
                <span>{{ t("status.colPid") }}</span>
              </button>
            </th>
            <th class="col-actions">{{ t("status.actionsCol") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-if="statusStore.processes.length === 0">
            <td colspan="6" class="process-empty">
              {{ t("status.emptyProcesses") }}
            </td>
          </tr>
          <tr
            v-for="proc in statusStore.processes"
            :key="proc.pid"
            :class="{ protected: proc.protected }"
          >
            <td class="col-name">
              <div class="process-name-cell">
                <span class="process-name truncate" :title="proc.exePath ?? proc.name">
                  {{ proc.name }}
                </span>
                <span
                  v-if="proc.protected"
                  class="badge process-lock-badge"
                  :title="t('status.protectedProcess')"
                >
                  <Icon name="lock" :size="10" />
                  <span>{{ t("status.protectedBadge") }}</span>
                </span>
              </div>
            </td>
            <td class="col-num mono-num">{{ formatBytes(proc.memoryBytes) }}</td>
            <td class="col-cpu mono-num">
              <div class="process-cpu-cell">
                <div class="process-cpu-track" aria-hidden="true">
                  <div
                    class="process-cpu-fill"
                    :style="{ width: `${Math.min(100, Math.max(0, proc.cpuPercent))}%` }"
                  />
                </div>
                <span>{{ proc.cpuPercent.toFixed(1) }}%</span>
              </div>
            </td>
            <td class="col-energy mono-num">
              <span v-if="!allEnergyNull && proc.energyImpact != null">
                {{ proc.energyImpact.toFixed(1) }}
              </span>
              <span v-else class="muted">—</span>
            </td>
            <td class="col-pid mono-num">{{ proc.pid }}</td>
            <td class="col-actions">
              <div class="process-actions">
                <button
                  type="button"
                  class="btn btn-sm"
                  :disabled="proc.protected"
                  :title="proc.protected ? t('status.protectedProcess') : t('status.killBtn')"
                  @click="statusStore.requestKill(proc, false)"
                >
                  {{ t("status.killBtn") }}
                </button>
                <button
                  type="button"
                  class="btn btn-sm btn-danger"
                  :disabled="proc.protected"
                  :title="proc.protected ? t('status.protectedProcess') : t('status.forceKillBtn')"
                  @click="statusStore.requestKill(proc, true)"
                >
                  {{ t("status.forceKillBtn") }}
                </button>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
