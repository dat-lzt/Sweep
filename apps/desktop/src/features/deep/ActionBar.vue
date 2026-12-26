<script setup lang="ts">
import { computed } from "vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

const isDanger = computed(
  () => sweep.deleteStrategy === "permanent" || sweep.activeModule === "trash",
);

const modeText = computed(() =>
  isDanger.value
    ? t("deep.rail.strategyPermanentShort")
    : t("deep.rail.strategyTrashShort"),
);
</script>

<template>
  <footer class="glass-footer actionbar">
    <div class="actionbar-left">
      <span class="actionbar-summary">
        {{
          t("deep.table.selectedFull", {
            selected: sweep.selectedCount,
            selectedSize: formatBytes(sweep.selectedBytes),
          })
        }}
      </span>
      <span class="actionbar-mode">
        {{ t("deep.table.modePrefix", { mode: modeText }) }}
      </span>
      <span
        v-if="sweep.cleaning && sweep.cleanProgress"
        class="badge badge-accent mono-num"
      >
        {{ sweep.cleanProgress.completed }} / {{ sweep.cleanProgress.total }} ·
        {{ formatBytes(sweep.cleanProgress.reclaimedBytes) }}
      </span>
    </div>

    <div class="actionbar-right">
      <button
        type="button"
        class="btn"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.exportCurrentReport()"
      >
        <Icon name="export" :size="14" />
        <span>{{ t("deep.actions.exportReport") }}</span>
      </button>
      <button
        type="button"
        class="btn"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.startDeepScan([sweep.activeModule])"
      >
        <span>{{ t("deep.actions.rescan") }}</span>
      </button>
      <button
        v-if="sweep.cleaning"
        type="button"
        class="btn btn-danger"
        @click="sweep.cancelActiveClean()"
      >
        {{ t("deep.actions.cancelClean") }}
      </button>
      <button
        v-else
        type="button"
        class="btn"
        :class="isDanger ? 'btn-danger' : 'btn-primary'"
        style="padding: 0 20px"
        :disabled="sweep.scanning || sweep.selectedCount === 0"
        @click="sweep.requestDeepClean()"
      >
        <span>{{ t("deep.actions.cleanSelected", { count: sweep.selectedCount }) }}</span>
      </button>
    </div>
  </footer>
</template>
