<script setup lang="ts">
import { ALL_MODULES, type ModuleId } from "@sweep/contracts";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

function select(mod: ModuleId): void {
  sweep.activeModule = mod;
}
</script>

<template>
  <nav class="module-tabs" role="tablist">
    <button
      v-for="mod in ALL_MODULES"
      :key="mod"
      type="button"
      role="tab"
      :aria-selected="sweep.activeModule === mod"
      class="module-tab"
      :class="{ active: sweep.activeModule === mod }"
      @click="select(mod)"
    >
      <span>{{ t(`deep.modules.${mod}`) }}</span>
      <span v-if="sweep.moduleStats[mod].count > 0" class="tab-count">
        {{ sweep.moduleStats[mod].count }} · {{ formatBytes(sweep.moduleStats[mod].bytes) }}
      </span>
    </button>
  </nav>
</template>
