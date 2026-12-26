<script setup lang="ts">
import { watch } from "vue";
import DialogSheet from "../../components/DialogSheet.vue";
import EmptyState from "../../components/EmptyState.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, formatDateTime } from "../../lib/format";
import { t } from "../../i18n";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const sweep = useSweepStore();

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      void sweep.refreshHistory();
    }
  },
);
</script>

<template>
  <DialogSheet :open="open" :title="t('history.title')" max-width="540px" @close="emit('close')">
    <EmptyState
      v-if="!sweep.history.length"
      :title="t('history.empty')"
      :description="t('quick.idleDesc')"
      icon="clock"
    />
    <div v-for="entry in sweep.history" :key="entry.id" class="history-card">
      <div class="rail-row">
        <span class="mono-num" style="font-size: 16px; font-weight: 650">
          {{ formatBytes(entry.reclaimedBytes) }}
        </span>
        <span class="mono-num" style="font-size: 11px; color: var(--text-muted)">
          {{ formatDateTime(entry.timestampMs) }}
        </span>
      </div>
      <div style="display: flex; gap: 6px; flex-wrap: wrap">
        <span class="badge">{{ entry.mode === "quick" ? t("app.modeQuick") : t("app.modeDeep") }}</span>
        <span class="badge">
          {{ entry.strategy === "trash" ? t("history.trash") : t("history.permanent") }}
        </span>
        <span class="badge badge-success">{{ t("history.cleaned", { count: entry.cleanedCount }) }}</span>
        <span v-if="entry.skippedCount > 0" class="badge badge-warning">
          {{ t("history.skipped", { count: entry.skippedCount }) }}
        </span>
        <span v-if="entry.failedCount > 0" class="badge badge-danger">
          {{ t("history.failed", { count: entry.failedCount }) }}
        </span>
        <span v-if="entry.cancelled" class="badge">{{ t("history.cancelled") }}</span>
      </div>
    </div>

    <template #footer>
      <button
        type="button"
        class="btn btn-danger"
        :disabled="!sweep.history.length"
        @click="sweep.clearAllHistory()"
      >
        {{ t("history.clear") }}
      </button>
      <button type="button" class="btn btn-primary" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
