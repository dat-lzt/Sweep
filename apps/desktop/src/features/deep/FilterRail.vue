<script setup lang="ts">
import { computed } from "vue";
import type { KeepStrategy, RiskLevel } from "@sweep/contracts";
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

const keepOptions = computed<Array<{ value: KeepStrategy; label: string }>>(() => [
  { value: "oldest", label: t("deep.rail.keepOldest") },
  { value: "newest", label: t("deep.rail.keepNewest") },
  { value: "shallowest", label: t("deep.rail.keepShallowest") },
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
    <!-- Filters -->
    <div class="rail-section">
      <div class="rail-label">{{ t("deep.rail.filterTitle") }}</div>
      <div style="font-size: 11.5px; color: var(--text-secondary)">
        {{ t("deep.rail.riskLabel") }}
      </div>
      <Segmented v-model="sweep.filters.risk" :options="riskOptions" />

      <div class="rail-row" style="margin-top: 6px">
        <span style="font-size: 12px; color: var(--text-secondary)">
          {{ t("deep.rail.minSizeLabel") }}
        </span>
        <input
          v-model.number="sweep.filters.minSizeMb"
          type="number"
          min="0"
          class="num-input"
          style="width: 78px"
        />
      </div>

      <div class="rail-row">
        <span style="font-size: 12px; color: var(--text-secondary)">
          {{ t("deep.rail.minDaysLabel") }}
        </span>
        <input
          v-model.number="sweep.filters.minIdleDays"
          type="number"
          min="0"
          class="num-input"
          style="width: 78px"
        />
      </div>
    </div>

    <!-- Keep strategy cards for Duplicates -->
    <div v-if="sweep.activeModule === 'duplicates'" class="rail-section">
      <div class="rail-label">{{ t("deep.rail.keepStrategyLabel") }}</div>
      <div class="choice-stack">
        <button
          v-for="opt in keepOptions"
          :key="opt.value"
          type="button"
          class="choice-card"
          :class="{ active: sweep.filters.keepStrategy === opt.value }"
          @click="sweep.applyKeepStrategy(opt.value)"
        >
          <Icon name="copy" :size="14" />
          <span>{{ opt.label }}</span>
          <span class="radio-dot" />
        </button>
      </div>
      <div class="callout callout-info">
        <Icon name="shield" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.dupNotice") }}</span>
      </div>
    </div>

    <!-- Scan Roots -->
    <div v-if="activeRootsKey" class="rail-section">
      <div class="rail-row">
        <div class="rail-label">{{ t("deep.rail.rootsTitle") }}</div>
        <button type="button" class="link-btn" @click="addRoot">
          <Icon name="plus" :size="12" />
          <span>{{ t("deep.actions.addRoot") }}</span>
        </button>
      </div>
      <div v-if="!activeRoots.length" style="font-size: 11.5px; color: var(--text-muted)">
        {{ t("deep.rail.noCustomRoots") }}
      </div>
      <div v-for="dir in activeRoots" :key="dir" class="root-chip">
        <Icon name="folder" :size="12" style="color: var(--text-muted); flex-shrink: 0" />
        <span class="mono truncate" style="flex: 1" :title="dir">{{ dir }}</span>
        <button
          type="button"
          class="link-btn subtle"
          style="padding: 2px"
          :aria-label="t('app.delete')"
          @click="removeRoot(dir)"
        >
          <Icon name="x" :size="12" />
        </button>
      </div>
    </div>

    <!-- Removal mode choice cards -->
    <div class="rail-section">
      <div class="rail-label">{{ t("deep.rail.strategyTitle") }}</div>
      <div v-if="sweep.activeModule !== 'trash'" class="choice-stack">
        <button
          type="button"
          class="choice-card"
          :class="{ active: sweep.deleteStrategy === 'trash' }"
          :disabled="sweep.cleaning"
          @click="sweep.deleteStrategy = 'trash'"
        >
          <Icon name="shield" :size="14" />
          <span>{{ t("deep.rail.strategyTrash") }}</span>
          <span class="radio-dot" />
        </button>
        <button
          type="button"
          class="choice-card"
          :class="{ 'active-danger': sweep.deleteStrategy === 'permanent' }"
          :disabled="sweep.cleaning"
          @click="sweep.deleteStrategy = 'permanent'"
        >
          <Icon name="warn" :size="14" />
          <span>{{ t("deep.rail.strategyPermanent") }}</span>
          <span class="radio-dot" />
        </button>
      </div>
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
