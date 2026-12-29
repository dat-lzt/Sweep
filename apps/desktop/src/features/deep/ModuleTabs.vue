<script setup lang="ts">
import { computed } from "vue";
import { ALL_MODULES, type ModuleId } from "@sweep/contracts";
import Icon, { type IconName } from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

const modules: Array<{ id: ModuleId; icon: IconName }> = [
  { id: "junk", icon: "spark" },
  { id: "trash", icon: "trash" },
  { id: "dev", icon: "terminal" },
  { id: "uninstall", icon: "uninstall" },
  { id: "large", icon: "archive" },
  { id: "duplicates", icon: "copy" },
  { id: "hygiene", icon: "hygiene" },
  { id: "ai", icon: "ai" },
];

// Exclude uninstall (currently installed app bundles + live matched data dirs)
// so sidebar total does not conflate installed software with cleanable space.
const totalReviewBytes = computed(() =>
  ALL_MODULES.filter((m) => m !== "uninstall").reduce(
    (acc, m) => acc + sweep.moduleStats[m].bytes,
    0,
  ),
);

function select(mod: ModuleId): void {
  sweep.activeModule = mod;
}

function statLabel(mod: ModuleId): string {
  const s = sweep.moduleStats[mod];
  if (mod === "hygiene") {
    return s.count > 0 ? t("deep.sidebar.itemsUnit", { count: s.count }) : sweep.scannedModules.has(mod) ? "0" : "—";
  }
  if (s.bytes > 0) return formatBytes(s.bytes);
  if (s.count > 0) return t("deep.sidebar.itemsUnit", { count: s.count });
  return sweep.scannedModules.has(mod) ? "0" : "—";
}
</script>

<template>
  <aside class="sidebar" role="tablist" aria-orientation="vertical">
    <div class="sidebar-top">
      <nav class="sidebar-nav" :aria-label="t('app.modeDeep')">
      <button
        v-for="mod in modules"
        :key="mod.id"
        type="button"
        role="tab"
        :aria-selected="sweep.activeModule === mod.id"
        class="nav-item"
        :class="{ active: sweep.activeModule === mod.id }"
        @click="select(mod.id)"
      >
        <span class="nav-left">
          <span class="nav-icon-inline">
            <Icon :name="mod.icon" :size="15" />
          </span>
          <span class="nav-label truncate">{{ t(`deep.modules.${mod.id}`) }}</span>
        </span>
        <span class="nav-metric">{{ statLabel(mod.id) }}</span>
      </button>
    </nav>
    </div>

    <div class="sidebar-summary-card">
      <div>
        <div class="sidebar-summary-label">{{ t("deep.sidebar.totalLabel") }}</div>
        <div class="sidebar-summary-value">{{ formatBytes(totalReviewBytes) }}</div>
      </div>

      <button
        v-if="sweep.scanning"
        type="button"
        class="btn btn-sm"
        style="width: 100%"
        @click="sweep.cancelActiveScan()"
      >
        <Icon name="spinner" :size="13" />
        <span>{{ t("deep.actions.cancelScan") }}</span>
      </button>
      <button
        v-else
        type="button"
        class="btn btn-primary btn-sm"
        style="width: 100%"
        :disabled="sweep.cleaning"
        @click="sweep.startDeepScan([...ALL_MODULES])"
      >
        <Icon name="search" :size="13" />
        <span>{{ t("deep.actions.scanAll") }}</span>
      </button>
    </div>
  </aside>
</template>
