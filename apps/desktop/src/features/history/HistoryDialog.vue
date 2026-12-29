<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { Mode } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import * as api from "../../lib/api";
import { formatError } from "../../lib/errors";
import { formatBytes, formatDateTime } from "../../lib/format";
import { t } from "../../i18n";

type HistoryFilter = "all" | Mode;

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const sweep = useSweepStore();
const filter = ref<HistoryFilter>("all");
const exporting = ref(false);

const filterTabs: { id: HistoryFilter; labelKey: string }[] = [
  { id: "all", labelKey: "history.filterAll" },
  { id: "quick", labelKey: "app.modeQuick" },
  { id: "deep", labelKey: "app.modeDeep" },
];

const filteredHistory = computed(() =>
  filter.value === "all"
    ? sweep.history
    : sweep.history.filter((entry) => entry.mode === filter.value),
);

const totalBytes = computed(() =>
  sweep.history.reduce((acc, entry) => acc + entry.reclaimedBytes, 0),
);

async function openSystemTrash(): Promise<void> {
  try {
    await api.openTrash();
  } catch {
    // Non-fatal in browser preview
  }
}

async function exportHistoryJson(): Promise<void> {
  if (!sweep.history.length || exporting.value) return;
  exporting.value = true;
  try {
    const target = await api.pickTextSavePath(
      `sweep-history-${Date.now()}.json`,
      "JSON",
      ["json"],
    );
    if (!target) return;
    await api.exportTextFile(target, JSON.stringify(sweep.history, null, 2));
    sweep.showToast(t("history.exportSuccess"));
  } catch (err) {
    sweep.showToast(t("history.exportFailed", { message: formatError(err) }));
  } finally {
    exporting.value = false;
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      filter.value = "all";
      void sweep.refreshHistory();
    }
  },
);
</script>

<template>
  <DialogSheet :open="open" :title="t('history.title')" max-width="580px" @close="emit('close')">
    <template v-if="sweep.history.length" #header-extra>
      <span class="history-total mono-num">
        {{ t("history.cumulative", { size: formatBytes(totalBytes) }) }}
      </span>
    </template>

    <div v-if="sweep.history.length" class="history-toolbar">
      <div class="seg seg-pill history-filter-seg" role="tablist">
        <button
          v-for="tab in filterTabs"
          :key="tab.id"
          type="button"
          role="tab"
          :aria-selected="filter === tab.id"
          class="seg-btn"
          :class="{ active: filter === tab.id }"
          @click="filter = tab.id"
        >
          {{ t(tab.labelKey) }}
        </button>
      </div>
      <span class="history-count mono-num">
        {{ t("history.subtitle", { count: filteredHistory.length, size: formatBytes(filteredHistory.reduce((s, e) => s + e.reclaimedBytes, 0)) }) }}
      </span>
    </div>

    <EmptyState
      v-if="!filteredHistory.length"
      :title="t('history.empty')"
      description=""
      icon="clock"
    />
    <div v-else class="history-card-list">
      <div v-for="entry in filteredHistory" :key="entry.id" class="history-card-row">
        <div class="history-card-main">
          <div class="history-card-head">
            <span class="history-row-title truncate">
              {{
                entry.strategy === "trash"
                  ? t("history.modeTrash", {
                      mode: entry.mode === "quick" ? t("app.modeQuick") : t("app.modeDeep"),
                    })
                  : t("history.modePermanent", {
                      mode: entry.mode === "quick" ? t("app.modeQuick") : t("app.modeDeep"),
                    })
              }}
            </span>
            <span
              class="badge"
              :class="
                entry.cancelled
                  ? 'badge-caution'
                  : entry.strategy === 'trash'
                    ? 'badge-success'
                    : ''
              "
            >
              {{
                entry.cancelled
                  ? t("history.statusCancelled")
                  : entry.strategy === "trash"
                    ? t("history.statusRecoverable")
                    : t("history.statusPermanent")
              }}
            </span>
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
          </div>
        </div>
        <div class="history-card-side">
          <span
            class="history-row-size"
            :class="{ muted: entry.strategy !== 'trash' }"
          >
            {{ formatBytes(entry.reclaimedBytes) }}
          </span>
          <button
            v-if="entry.strategy === 'trash'"
            type="button"
            class="btn btn-sm"
            @click="openSystemTrash"
          >
            {{ t("history.openTrash") }}
          </button>
        </div>
      </div>
    </div>

    <template #footer>
      <button
        type="button"
        class="btn history-footer-lead"
        :disabled="!sweep.history.length || exporting"
        @click="exportHistoryJson"
      >
        <Icon :name="exporting ? 'spinner' : 'export'" :size="13" />
        <span>{{ t("history.exportJson") }}</span>
      </button>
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
