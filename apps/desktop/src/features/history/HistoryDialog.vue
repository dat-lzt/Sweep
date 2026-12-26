<script setup lang="ts">
import { computed, watch } from "vue";
import DialogSheet from "../../components/DialogSheet.vue";
import EmptyState from "../../components/EmptyState.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes, formatDateTime } from "../../lib/format";
import { t } from "../../i18n";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const sweep = useSweepStore();

const totalBytes = computed(() =>
  sweep.history.reduce((acc, entry) => acc + entry.reclaimedBytes, 0),
);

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
  <DialogSheet :open="open" :title="t('history.title')" max-width="520px" @close="emit('close')">
    <template v-if="sweep.history.length" #header-extra>
      <span class="mono-num" style="font-size: 11.5px; color: var(--text-secondary)">
        {{ t("history.subtitle", { count: sweep.history.length, size: formatBytes(totalBytes) }) }}
      </span>
    </template>

    <EmptyState
      v-if="!sweep.history.length"
      :title="t('history.empty')"
      description=""
      icon="clock"
    />
    <div v-else class="history-list">
      <div v-for="entry in sweep.history" :key="entry.id" class="history-row">
        <div style="min-width: 0">
          <div class="history-row-title truncate">
            {{
              entry.strategy === "trash"
                ? t("history.modeTrash", {
                    mode: entry.mode === "quick" ? t("app.modeQuick") : t("app.modeDeep"),
                  })
                : t("history.modePermanent", {
                    mode: entry.mode === "quick" ? t("app.modeQuick") : t("app.modeDeep"),
                  })
            }}
          </div>
          <div class="history-row-meta">
            {{
              t("history.rowMeta", {
                time: formatDateTime(entry.timestampMs),
                count: entry.cleanedCount,
              })
            }}
            <template v-if="entry.skippedCount > 0">
              · {{ t("history.skipped", { count: entry.skippedCount }) }}
            </template>
            <template v-if="entry.failedCount > 0">
              · {{ t("history.failed", { count: entry.failedCount }) }}
            </template>
            <template v-if="entry.cancelled">
              · {{ t("history.cancelled") }}
            </template>
          </div>
        </div>
        <span class="history-row-size">{{ formatBytes(entry.reclaimedBytes) }}</span>
      </div>
    </div>

    <template #footer>
      <button
        type="button"
        class="btn"
        :disabled="!sweep.history.length"
        @click="sweep.clearAllHistory()"
      >
        {{ t("history.clear") }}
      </button>
      <button type="button" class="btn btn-secondary-glass" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
