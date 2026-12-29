<script setup lang="ts">
import { ref } from "vue";
import ModuleTabs from "./ModuleTabs.vue";
import ResultTable from "./ResultTable.vue";
import FilterRail from "./FilterRail.vue";
import ActionBar from "./ActionBar.vue";
import { useSweepStore } from "../../stores/sweep";
import { t } from "../../i18n";

const sweep = useSweepStore();
const showDrawer = ref(false);

function setMode(next: "quick" | "deep"): void {
  if (sweep.scanning || sweep.cleaning || sweep.mode === next) return;
  sweep.setMode(next);
}
</script>

<template>
  <div class="deep-shell">
    <div class="deep-subbar">
      <div class="seg seg-pill sub-pill" role="tablist" :aria-label="t('nav.clean')">
        <button
          type="button"
          role="tab"
          :aria-selected="sweep.mode === 'quick'"
          class="seg-btn"
          :class="{ active: sweep.mode === 'quick' }"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="setMode('quick')"
        >
          {{ t("app.modeQuick") }}
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="sweep.mode === 'deep'"
          class="seg-btn"
          :class="{ active: sweep.mode === 'deep' }"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="setMode('deep')"
        >
          {{ t("app.modeDeep") }}
        </button>
      </div>
    </div>

    <div class="deep-body">
      <ModuleTabs />
      <section class="deep-stage">
        <ResultTable @open-filters="showDrawer = true" />
        <ActionBar />
        <Transition name="drawer-slide">
          <FilterRail v-if="showDrawer" @close="showDrawer = false" />
        </Transition>
      </section>
    </div>
  </div>
</template>
