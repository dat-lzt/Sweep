<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import type { Appearance, TopTab } from "@sweep/contracts";
import BrandMark from "./components/BrandMark.vue";
import Icon, { type IconName } from "./components/Icon.vue";
import ConfirmPermanentModal from "./components/ConfirmPermanentModal.vue";
import FdaBanner from "./components/FdaBanner.vue";
import QuickWorkbench from "./features/quick/QuickWorkbench.vue";
import DeepWorkbench from "./features/deep/DeepWorkbench.vue";
import AppsWorkbench from "./features/apps/AppsWorkbench.vue";
import OptimizeWorkbench from "./features/optimize/OptimizeWorkbench.vue";
import DiskMapWorkbench from "./features/diskmap/DiskMapWorkbench.vue";
import StatusWorkbench from "./features/status/StatusWorkbench.vue";
import DoctorDialog from "./features/status/DoctorDialog.vue";
import HistoryDialog from "./features/history/HistoryDialog.vue";
import SettingsDialog from "./features/settings/SettingsDialog.vue";
import AboutDialog from "./features/about/AboutDialog.vue";
import UtilitiesDialog from "./features/utilities/UtilitiesDialog.vue";
import CleanScreenOverlay from "./features/utilities/CleanScreenOverlay.vue";
import TrayPopoverView from "./features/utilities/TrayPopoverView.vue";
import { useSettingsStore } from "./stores/settings";
import { useSweepStore } from "./stores/sweep";
import { useShellStore } from "./stores/shell";
import { useAppsStore } from "./stores/apps";
import { useDiskMapStore } from "./stores/diskmap";
import { useStatusStore } from "./stores/status";
import { useDoctorStore } from "./stores/doctor";
import { useUtilitiesStore } from "./stores/utilities";
import { onOpenCleanScreen } from "./lib/api";
import { useThemeAndLocale } from "./composables/useThemeAndLocale";
import { useShortcuts } from "./composables/useShortcuts";
import { t } from "./i18n";

const settingsStore = useSettingsStore();
const sweep = useSweepStore();
const shell = useShellStore();
const appsStore = useAppsStore();
const diskmapStore = useDiskMapStore();
const statusStore = useStatusStore();
const doctorStore = useDoctorStore();
const utilitiesStore = useUtilitiesStore();
let unlistenCleanScreen: (() => void) | null = null;

const showHistory = ref(false);
const showSettings = ref(false);
const showAbout = ref(false);
const showUtilities = ref(false);

const isTrayPopoverMode =
  typeof window !== "undefined" &&
  new URLSearchParams(window.location.search).get("view") === "tray";

const navTabs: { id: TopTab; labelKey: string; icon: IconName }[] = [
  { id: "clean", labelKey: "nav.clean", icon: "spark" },
  { id: "apps", labelKey: "nav.apps", icon: "package" },
  { id: "optimize", labelKey: "nav.optimize", icon: "bolt" },
  { id: "diskmap", labelKey: "nav.diskmap", icon: "chart" },
  { id: "status", labelKey: "nav.status", icon: "gauge" },
];

useThemeAndLocale();

const themeIcon = computed<IconName>(() => {
  if (settingsStore.settings.appearance === "light") return "sun";
  if (settingsStore.settings.appearance === "dark") return "moon";
  return "monitor";
});

function cycleTheme(): void {
  const order: Appearance[] = ["dark", "light", "system"];
  const idx = order.indexOf(settingsStore.settings.appearance);
  const next = order[(idx + 1) % order.length];
  void settingsStore.update({ appearance: next });
}

useShortcuts({
  onEscape: () => {
    if (sweep.confirmModal.open) {
      sweep.cancelPendingConfirm();
    } else if (appsStore.uninstallModal.open) {
      if (!appsStore.uninstalling) appsStore.closeUninstall();
    } else if (diskmapStore.confirmTrashOpen) {
      if (!diskmapStore.trashing) diskmapStore.cancelTrash();
    } else if (statusStore.killModal.open) {
      if (!statusStore.killing) statusStore.cancelKill();
    } else if (statusStore.staleModalOpen) {
      statusStore.closeStaleDev();
    } else if (doctorStore.open) {
      doctorStore.close();
    } else if (showHistory.value) {
      showHistory.value = false;
    } else if (showSettings.value) {
      showSettings.value = false;
    } else if (showAbout.value) {
      showAbout.value = false;
    } else if (showUtilities.value) {
      showUtilities.value = false;
    }
  },
  onRescan: () => {
    if (shell.activeTab !== "clean" || sweep.scanning || sweep.cleaning) return;
    if (sweep.mode === "quick") {
      void sweep.startQuickScan();
    } else {
      void sweep.startDeepScan([sweep.activeModule]);
    }
  },
});

onMounted(async () => {
  await settingsStore.init();
  if (isTrayPopoverMode) return;
  sweep.hydrateFromSettings();
  await Promise.all([sweep.refreshHistory(), shell.initCapabilities()]);
  try {
    unlistenCleanScreen = await onOpenCleanScreen(() => {
      utilitiesStore.startCleanScreen();
    });
  } catch {
    // Non-fatal in browser preview
  }
});

onUnmounted(() => {
  if (unlistenCleanScreen) {
    unlistenCleanScreen();
    unlistenCleanScreen = null;
  }
});
</script>

<template>
  <template v-if="isTrayPopoverMode">
    <TrayPopoverView />
    <CleanScreenOverlay />
  </template>
  <div v-else class="shell">
    <!-- Layered Optical Atmospheric Light Field -->
    <div aria-hidden="true" class="ambient-layer">
      <div class="ambient-grid" />
      <div class="ambient-orb-primary" />
      <div class="ambient-orb-secondary" />
      <div class="ambient-orb-center" />
    </div>

    <!-- Option B macOS Overlay: transparent 32px window-control strip + 56px nav row -->
    <div class="window-drag-bar" data-tauri-drag-region />

    <header class="topbar" data-tauri-drag-region>
      <div class="topbar-spacer" data-tauri-drag-region aria-hidden="true" />

      <div class="topbar-center">
        <nav class="seg seg-pill topbar-nav-seg" role="tablist" :aria-label="t('app.name')">
          <BrandMark :size="30" circle class="topbar-brand-medallion" />
          <button
            v-for="tab in navTabs"
            :key="tab.id"
            type="button"
            role="tab"
            :aria-selected="shell.activeTab === tab.id"
            class="seg-btn"
            :class="{ active: shell.activeTab === tab.id }"
            @click="shell.setTab(tab.id)"
          >
            <span>{{ t(tab.labelKey) }}</span>
          </button>
        </nav>
      </div>

      <div class="topbar-actions">
        <button
          type="button"
          class="btn btn-icon"
          :title="t('utilities.title')"
          :aria-label="t('utilities.title')"
          @click="showUtilities = true"
        >
          <Icon name="layers" :size="15" />
        </button>
        <button
          type="button"
          class="btn btn-icon"
          :title="t('app.themeCycle')"
          :aria-label="t('app.themeCycle')"
          @click="cycleTheme"
        >
          <Icon :name="themeIcon" :size="15" />
        </button>
        <button
          type="button"
          class="btn btn-icon"
          :title="t('app.history')"
          :aria-label="t('app.history')"
          @click="showHistory = true"
        >
          <Icon name="history" :size="15" />
        </button>
        <button
          type="button"
          class="btn btn-icon"
          :title="t('app.settings')"
          :aria-label="t('app.settings')"
          @click="showSettings = true"
        >
          <Icon name="settings" :size="15" />
        </button>
        <button
          type="button"
          class="btn btn-icon"
          :title="t('app.about')"
          :aria-label="t('app.about')"
          @click="showAbout = true"
        >
          <Icon name="info" :size="15" />
        </button>
      </div>
    </header>

    <div class="shell-content">
      <Transition name="fade-slide" mode="out-in">
        <QuickWorkbench v-if="shell.activeTab === 'clean' && sweep.mode === 'quick'" key="quick" />
        <DeepWorkbench v-else-if="shell.activeTab === 'clean'" key="deep" />
        <AppsWorkbench v-else-if="shell.activeTab === 'apps'" key="apps" />
        <OptimizeWorkbench v-else-if="shell.activeTab === 'optimize'" key="optimize" />
        <DiskMapWorkbench v-else-if="shell.activeTab === 'diskmap'" key="diskmap" />
        <StatusWorkbench v-else key="status" />
      </Transition>
    </div>

    <FdaBanner />

    <HistoryDialog :open="showHistory" @close="showHistory = false" />
    <SettingsDialog :open="showSettings" @close="showSettings = false" />
    <AboutDialog :open="showAbout" @close="showAbout = false" />
    <UtilitiesDialog :open="showUtilities" @close="showUtilities = false" />
    <CleanScreenOverlay />
    <DoctorDialog />

    <ConfirmPermanentModal
      :open="sweep.confirmModal.open"
      :kind="sweep.confirmModal.kind"
      :count="sweep.confirmModal.count"
      :bytes="sweep.confirmModal.bytes"
      @cancel="sweep.cancelPendingConfirm()"
      @confirm="sweep.confirmPendingClean()"
    />

    <Transition name="fade-slide">
      <div v-if="sweep.toastMessage" class="toast" role="status">
        {{ sweep.toastMessage }}
      </div>
    </Transition>
  </div>
</template>
