<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { Mode } from "@sweep/contracts";
import markUrl from "./assets/mark.png";
import Icon from "./components/Icon.vue";
import Segmented from "./components/Segmented.vue";
import ConfirmPermanentModal from "./components/ConfirmPermanentModal.vue";
import QuickWorkbench from "./features/quick/QuickWorkbench.vue";
import DeepWorkbench from "./features/deep/DeepWorkbench.vue";
import HistoryDialog from "./features/history/HistoryDialog.vue";
import SettingsDialog from "./features/settings/SettingsDialog.vue";
import AboutDialog from "./features/about/AboutDialog.vue";
import { useSettingsStore } from "./stores/settings";
import { useSweepStore } from "./stores/sweep";
import { useThemeAndLocale } from "./composables/useThemeAndLocale";
import { useShortcuts } from "./composables/useShortcuts";
import { t } from "./i18n";

const settingsStore = useSettingsStore();
const sweep = useSweepStore();

const showHistory = ref(false);
const showSettings = ref(false);
const showAbout = ref(false);

useThemeAndLocale();

const modeOptions = computed(() => [
  { value: "quick" as Mode, label: t("app.modeQuick") },
  { value: "deep" as Mode, label: t("app.modeDeep") },
]);

useShortcuts({
  onEscape: () => {
    if (sweep.confirmModal.open) {
      sweep.cancelPendingConfirm();
    } else if (showHistory.value) {
      showHistory.value = false;
    } else if (showSettings.value) {
      showSettings.value = false;
    } else if (showAbout.value) {
      showAbout.value = false;
    }
  },
  onRescan: () => {
    if (sweep.scanning || sweep.cleaning) return;
    if (sweep.mode === "quick") {
      void sweep.startQuickScan();
    } else {
      void sweep.startDeepScan([sweep.activeModule]);
    }
  },
});

onMounted(async () => {
  await settingsStore.init();
  sweep.hydrateFromSettings();
});
</script>

<template>
  <div class="shell">
    <header class="topbar">
      <div class="brand">
        <img :src="markUrl" alt="Sweep" class="brand-mark" />
        <strong>{{ t("app.name") }}</strong>
        <span class="badge badge-success">{{ t("app.localBadge") }}</span>
      </div>

      <div class="topbar-center" style="width: 220px">
        <Segmented
          :model-value="sweep.mode"
          :options="modeOptions"
          :disabled="sweep.scanning || sweep.cleaning"
          @update:model-value="sweep.setMode"
        />
      </div>

      <div class="topbar-actions">
        <button
          type="button"
          class="btn btn-ghost btn-icon"
          :title="t('app.history')"
          :aria-label="t('app.history')"
          @click="showHistory = true"
        >
          <Icon name="history" :size="16" />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon"
          :title="t('app.settings')"
          :aria-label="t('app.settings')"
          @click="showSettings = true"
        >
          <Icon name="settings" :size="16" />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon"
          :title="t('app.about')"
          :aria-label="t('app.about')"
          @click="showAbout = true"
        >
          <Icon name="info" :size="16" />
        </button>
      </div>
    </header>

    <QuickWorkbench v-if="sweep.mode === 'quick'" />
    <DeepWorkbench v-else />

    <HistoryDialog :open="showHistory" @close="showHistory = false" />
    <SettingsDialog :open="showSettings" @close="showSettings = false" />
    <AboutDialog :open="showAbout" @close="showAbout = false" />

    <ConfirmPermanentModal
      :open="sweep.confirmModal.open"
      :kind="sweep.confirmModal.kind"
      :count="sweep.confirmModal.count"
      :bytes="sweep.confirmModal.bytes"
      @cancel="sweep.cancelPendingConfirm()"
      @confirm="sweep.confirmPendingClean()"
    />

    <div v-if="sweep.toastMessage" class="toast" role="status">
      {{ sweep.toastMessage }}
    </div>
  </div>
</template>
