<script setup lang="ts">
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();
</script>

<template>
  <footer class="actionbar">
    <div class="actionbar-left">
      <span class="badge mono-num">
        {{ sweep.selectedCount }} · {{ formatBytes(sweep.selectedBytes) }}
      </span>
      <span
        v-if="sweep.cleaning && sweep.cleanProgress"
        class="mono-num"
        style="font-size: 11.5px; color: var(--text-secondary)"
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
        {{ t("deep.actions.exportReport") }}
      </button>
      <button
        type="button"
        class="btn"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.startDeepScan([sweep.activeModule])"
      >
        <Icon name="refresh" :size="14" />
        {{ t("deep.actions.rescan") }}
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
        :class="
          sweep.deleteStrategy === 'permanent' || sweep.activeModule === 'trash'
            ? 'btn-danger'
            : 'btn-primary'
        "
        :disabled="sweep.scanning || sweep.selectedCount === 0"
        @click="sweep.requestDeepClean()"
      >
        {{ t("deep.actions.cleanSelected", { count: sweep.selectedCount }) }}
      </button>
    </div>
  </footer>
</template>
