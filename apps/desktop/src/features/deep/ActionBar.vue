<script setup lang="ts">
import { computed } from "vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

const moduleBytes = computed(() => sweep.moduleStats[sweep.activeModule].bytes);
const selectedPercent = computed(() => {
  if (moduleBytes.value <= 0) return 0;
  return Math.min(100, (sweep.selectedBytes / moduleBytes.value) * 100);
});
const isDanger = computed(
  () => sweep.deleteStrategy === "permanent" || sweep.activeModule === "trash",
);
</script>

<template>
  <footer class="actionbar">
    <div class="actionbar-left">
      <div class="selection-meter">
        <span class="mono-num" style="font-size: 12px; font-weight: 600">
          {{
            t("deep.table.selectedSummary", {
              selected: sweep.selectedCount,
              selectedSize: formatBytes(sweep.selectedBytes),
            })
          }}
        </span>
        <div class="progress-track" style="height: 3px">
          <div
            class="progress-fill"
            :class="{ danger: isDanger }"
            :style="{ width: `${selectedPercent}%` }"
          />
        </div>
      </div>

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
        <Icon name="download" :size="14" />
        <span>{{ t("deep.actions.exportReport") }}</span>
      </button>
      <button
        type="button"
        class="btn"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.startDeepScan([sweep.activeModule])"
      >
        <Icon name="refresh" :size="14" />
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
        :disabled="sweep.scanning || sweep.selectedCount === 0"
        @click="sweep.requestDeepClean()"
      >
        <Icon :name="isDanger ? 'warn' : 'spark'" :size="14" />
        <span>{{ t("deep.actions.cleanSelected", { count: sweep.selectedCount }) }}</span>
      </button>
    </div>
  </footer>
</template>
