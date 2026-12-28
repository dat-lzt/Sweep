<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const sweep = useSweepStore();

const exportMenuOpen = ref(false);
const exportMenuWrap = ref<HTMLElement | null>(null);
const exportTriggerBtn = ref<HTMLButtonElement | null>(null);

const isDanger = computed(
  () => sweep.deleteStrategy === "permanent" || sweep.activeModule === "trash",
);

const modeText = computed(() =>
  isDanger.value
    ? t("deep.rail.strategyPermanentShort")
    : t("deep.rail.strategyTrashShort"),
);

function toggleExportMenu(): void {
  exportMenuOpen.value = !exportMenuOpen.value;
}

function closeExportMenu(): void {
  exportMenuOpen.value = false;
}

function onExportJson(): void {
  closeExportMenu();
  void sweep.exportCurrentReport();
}

function onExportMarkdown(): void {
  closeExportMenu();
  void sweep.exportCurrentMarkdownReport();
}

function onDocumentClick(event: MouseEvent): void {
  if (!exportMenuOpen.value) return;
  const target = event.target as Node | null;
  if (exportMenuWrap.value && target && !exportMenuWrap.value.contains(target)) {
    closeExportMenu();
  }
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (!exportMenuOpen.value) return;
  if (event.key === "Escape") {
    event.stopPropagation();
    closeExportMenu();
    exportTriggerBtn.value?.focus();
  }
}

watch(
  () => sweep.scanning || sweep.cleaning,
  (busy) => {
    if (busy) closeExportMenu();
  },
);

onMounted(() => {
  document.addEventListener("click", onDocumentClick);
  document.addEventListener("keydown", onDocumentKeydown, true);
});

onUnmounted(() => {
  document.removeEventListener("click", onDocumentClick);
  document.removeEventListener("keydown", onDocumentKeydown, true);
});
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
      <div class="actionbar-meta-row">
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
    </div>

    <div class="actionbar-right">
      <button
        type="button"
        class="btn actionbar-btn actionbar-copy-btn"
        :title="t('deep.actions.copyMarkdown')"
        :aria-label="t('deep.actions.copyMarkdown')"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.copyCurrentMarkdownReport()"
      >
        <Icon name="copy" :size="13" />
        <span class="actionbar-copy-label">{{ t("deep.actions.copyMarkdown") }}</span>
      </button>

      <div ref="exportMenuWrap" class="export-menu-wrap">
        <button
          ref="exportTriggerBtn"
          type="button"
          class="btn actionbar-btn"
          aria-haspopup="menu"
          :aria-expanded="exportMenuOpen"
          :disabled="sweep.scanning || sweep.cleaning"
          @click="toggleExportMenu"
        >
          <Icon name="export" :size="13" />
          <span>{{ t("deep.actions.exportMenu") }}</span>
          <Icon name="chevronDown" :size="12" />
        </button>
        <Transition name="fade-slide">
          <div v-if="exportMenuOpen" class="export-popover" role="menu">
            <button
              type="button"
              class="export-popover-item"
              role="menuitem"
              @click="onExportJson"
            >
              {{ t("deep.actions.exportJsonShort") }}
            </button>
            <button
              type="button"
              class="export-popover-item"
              role="menuitem"
              @click="onExportMarkdown"
            >
              {{ t("deep.actions.exportMdShort") }}
            </button>
          </div>
        </Transition>
      </div>

      <button
        type="button"
        class="btn actionbar-btn"
        :disabled="sweep.scanning || sweep.cleaning"
        @click="sweep.startDeepScan([sweep.activeModule])"
      >
        <span>{{ t("deep.actions.rescan") }}</span>
      </button>
      <button
        v-if="sweep.cleaning"
        type="button"
        class="btn btn-danger actionbar-cta"
        @click="sweep.cancelActiveClean()"
      >
        {{ t("deep.actions.cancelClean") }}
      </button>
      <button
        v-else
        type="button"
        class="btn actionbar-cta"
        :class="isDanger ? 'btn-danger' : 'btn-primary'"
        :disabled="sweep.scanning || sweep.selectedCount === 0"
        @click="sweep.requestDeepClean()"
      >
        <span>{{ t("deep.actions.cleanSelected", { count: sweep.selectedCount }) }}</span>
      </button>
    </div>
  </footer>
</template>
