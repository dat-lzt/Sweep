<script setup lang="ts">
import { computed } from "vue";
import { ALL_MODULES, type DeleteStrategy, type KeepStrategy, type RiskLevel } from "@sweep/contracts";
import Segmented from "../../components/Segmented.vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { useSettingsStore } from "../../stores/settings";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const sweep = useSweepStore();
const settingsStore = useSettingsStore();

const riskOptions = computed(() => [
  { value: "all" as const, label: t("deep.risk.all") },
  { value: "safe" as RiskLevel, label: t("deep.risk.safe") },
  { value: "caution" as RiskLevel, label: t("deep.risk.caution") },
  { value: "advanced" as RiskLevel, label: t("deep.risk.advanced") },
]);

const keepOptions = computed(() => [
  { value: "oldest" as KeepStrategy, label: t("deep.rail.keepOldest") },
  { value: "newest" as KeepStrategy, label: t("deep.rail.keepNewest") },
  { value: "shallowest" as KeepStrategy, label: t("deep.rail.keepShallowest") },
]);

const strategyOptions = computed(() => [
  { value: "trash" as DeleteStrategy, label: t("deep.rail.strategyTrash") },
  { value: "permanent" as DeleteStrategy, label: t("deep.rail.strategyPermanent") },
]);

const activeRootsKey = computed<"devRoots" | "scanRoots" | null>(() => {
  if (sweep.activeModule === "dev") return "devRoots";
  if (["large", "duplicates", "hygiene"].includes(sweep.activeModule)) return "scanRoots";
  return null;
});

const activeRoots = computed(() => {
  if (!activeRootsKey.value) return [];
  return settingsStore.settings[activeRootsKey.value];
});

async function addRoot(): Promise<void> {
  if (!activeRootsKey.value) return;
  const dir = await api.pickDirectory();
  if (!dir) return;
  const next = [...activeRoots.value, dir];
  await settingsStore.update({ [activeRootsKey.value]: next });
}

async function removeRoot(dir: string): Promise<void> {
  if (!activeRootsKey.value) return;
  const next = activeRoots.value.filter((d) => d !== dir);
  await settingsStore.update({ [activeRootsKey.value]: next });
}
</script>

<template>
  <aside class="rail">
    <!-- Scan Controls -->
    <div class="rail-section">
      <div class="rail-label">{{ t("deep.rail.scanTitle") }}</div>
      <template v-if="sweep.scanning">
        <button type="button" class="btn" @click="sweep.cancelActiveScan()">
          <Icon name="spinner" :size="14" />
          {{ t("deep.actions.cancelScan") }}
        </button>
      </template>
      <template v-else>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="sweep.cleaning"
          @click="sweep.startDeepScan([sweep.activeModule])"
        >
          {{ t("deep.actions.scanModule") }}
        </button>
        <button
          type="button"
          class="btn"
          :disabled="sweep.cleaning"
          @click="sweep.startDeepScan([...ALL_MODULES])"
        >
          {{ t("deep.actions.scanAll") }}
        </button>
      </template>
    </div>

    <!-- Filters -->
    <div class="rail-section">
      <div class="rail-label">{{ t("deep.rail.filterTitle") }}</div>
      <input
        v-model="sweep.filters.keyword"
        type="search"
        class="text-input"
        :placeholder="t('deep.rail.keywordPlaceholder')"
      />
      <div style="font-size: 11px; color: var(--text-secondary)">
        {{ t("deep.rail.riskLabel") }}
      </div>
      <Segmented v-model="sweep.filters.risk" :options="riskOptions" />

      <div class="rail-row" style="margin-top: 4px">
        <span style="font-size: 11.5px; color: var(--text-secondary)">
          {{ t("deep.rail.minSizeLabel") }}
        </span>
        <input
          v-model.number="sweep.filters.minSizeMb"
          type="number"
          min="0"
          class="num-input"
          style="width: 84px"
        />
      </div>

      <div class="rail-row">
        <span style="font-size: 11.5px; color: var(--text-secondary)">
          {{ t("deep.rail.minDaysLabel") }}
        </span>
        <input
          v-model.number="sweep.filters.minIdleDays"
          type="number"
          min="0"
          class="num-input"
          style="width: 84px"
        />
      </div>
    </div>

    <!-- Keep strategy for Duplicates -->
    <div v-if="sweep.activeModule === 'duplicates'" class="rail-section">
      <div class="rail-label">{{ t("deep.rail.keepStrategyLabel") }}</div>
      <Segmented
        :model-value="sweep.filters.keepStrategy"
        :options="keepOptions"
        @update:model-value="sweep.applyKeepStrategy"
      />
      <div class="callout callout-info">
        <Icon name="shield" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.dupNotice") }}</span>
      </div>
    </div>

    <!-- Roots -->
    <div v-if="activeRootsKey" class="rail-section">
      <div class="rail-row">
        <div class="rail-label">{{ t("deep.rail.rootsTitle") }}</div>
        <button type="button" class="link-btn" @click="addRoot">
          {{ t("deep.actions.addRoot") }}
        </button>
      </div>
      <div v-if="!activeRoots.length" style="font-size: 11px; color: var(--text-muted)">
        {{ t("deep.rail.noCustomRoots") }}
      </div>
      <div v-for="dir in activeRoots" :key="dir" class="root-chip">
        <span class="mono truncate" :title="dir">{{ dir }}</span>
        <button type="button" class="link-btn subtle" @click="removeRoot(dir)">
          <Icon name="x" :size="12" />
        </button>
      </div>
    </div>

    <!-- Delete strategy -->
    <div class="rail-section">
      <div class="rail-label">{{ t("deep.rail.strategyTitle") }}</div>
      <Segmented
        v-if="sweep.activeModule !== 'trash'"
        v-model="sweep.deleteStrategy"
        :options="strategyOptions"
        :disabled="sweep.cleaning"
      />
      <div v-if="sweep.activeModule === 'trash'" class="callout callout-danger">
        <Icon name="warn" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.trashNotice") }}</span>
      </div>
      <div v-else-if="sweep.deleteStrategy === 'permanent'" class="callout callout-danger">
        <Icon name="warn" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.permanentNotice") }}</span>
      </div>
      <div v-if="sweep.activeModule === 'uninstall'" class="callout callout-warn">
        <Icon name="info" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.uninstallNotice") }}</span>
      </div>
    </div>
  </aside>
</template>
