<script setup lang="ts">
import { computed } from "vue";
import { ALL_MODULES, type ModuleId } from "@sweep/contracts";
import Icon, { type IconName } from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

const groups: Array<{ titleKey: string; modules: Array<{ id: ModuleId; icon: IconName }> }> = [
  {
    titleKey: "deep.groups.clean",
    modules: [
      { id: "junk", icon: "spark" },
      { id: "trash", icon: "trash" },
    ],
  },
  {
    titleKey: "deep.groups.optimize",
    modules: [
      { id: "dev", icon: "code" },
      { id: "uninstall", icon: "box" },
    ],
  },
  {
    titleKey: "deep.groups.analyze",
    modules: [
      { id: "large", icon: "drive" },
      { id: "duplicates", icon: "copy" },
      { id: "hygiene", icon: "link" },
    ],
  },
];

const maxBytes = computed(() => {
  let max = 0;
  for (const mod of ALL_MODULES) {
    max = Math.max(max, sweep.moduleStats[mod].bytes);
  }
  return max;
});

function select(mod: ModuleId): void {
  sweep.activeModule = mod;
}
</script>

<template>
  <aside class="sidebar" role="tablist" aria-orientation="vertical">
    <div v-for="group in groups" :key="group.titleKey" class="sidebar-group">
      <div class="sidebar-heading">{{ t(group.titleKey) }}</div>
      <button
        v-for="mod in group.modules"
        :key="mod.id"
        type="button"
        role="tab"
        :aria-selected="sweep.activeModule === mod.id"
        class="nav-item"
        :class="{ active: sweep.activeModule === mod.id }"
        @click="select(mod.id)"
      >
        <div class="nav-item-main">
          <div class="nav-left">
            <span class="nav-icon">
              <Icon :name="mod.icon" :size="13" />
            </span>
            <span class="nav-label truncate">{{ t(`deep.modules.${mod.id}`) }}</span>
          </div>
          <span v-if="sweep.moduleStats[mod.id].count > 0" class="nav-badge">
            {{ formatBytes(sweep.moduleStats[mod.id].bytes) }}
          </span>
          <span v-else-if="sweep.scannedModules.has(mod.id)" class="nav-badge">0</span>
        </div>
        <div v-if="sweep.moduleStats[mod.id].bytes > 0 && maxBytes > 0" class="nav-mini-bar">
          <div
            class="nav-mini-fill"
            :style="{ width: `${Math.max(4, (sweep.moduleStats[mod.id].bytes / maxBytes) * 100)}%` }"
          />
        </div>
      </button>
    </div>

    <div class="sidebar-footer">
      <button
        v-if="sweep.scanning"
        type="button"
        class="btn"
        style="width: 100%"
        @click="sweep.cancelActiveScan()"
      >
        <Icon name="spinner" :size="14" />
        <span>{{ t("deep.actions.cancelScan") }}</span>
      </button>
      <button
        v-else
        type="button"
        class="btn btn-primary"
        style="width: 100%"
        :disabled="sweep.cleaning"
        @click="sweep.startDeepScan([...ALL_MODULES])"
      >
        <Icon name="search" :size="14" />
        <span>{{ t("deep.actions.scanAll") }}</span>
      </button>
    </div>
  </aside>
</template>
