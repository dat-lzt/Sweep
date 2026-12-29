<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { AppSortKey, StartupScope } from "@sweep/contracts";
import Icon from "../../components/Icon.vue";
import Toggle from "../../components/Toggle.vue";
import AppListView from "./AppListView.vue";
import StartupListView from "./StartupListView.vue";
import UpdatesView from "./UpdatesView.vue";
import UninstallModal from "./UninstallModal.vue";
import BatchUninstallModal from "./BatchUninstallModal.vue";
import { useAppsStore, type AppsSubTab } from "../../stores/apps";
import { useSettingsStore } from "../../stores/settings";
import { useStartupStore } from "../../stores/startup";
import { useUpdatesStore, type UpdateSourceFilter } from "../../stores/updates";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const appsStore = useAppsStore();
const settingsStore = useSettingsStore();
const startupStore = useStartupStore();
const updatesStore = useUpdatesStore();

const searchExpanded = ref(false);
const isDragging = ref(false);
let dragDepth = 0;
let unlistenDrop: (() => void) | null = null;
let disposed = false;

const subTabs: { id: AppsSubTab; labelKey: string }[] = [
  { id: "uninstall", labelKey: "apps.tabUninstall" },
  { id: "startup", labelKey: "apps.tabStartup" },
  { id: "updates", labelKey: "apps.tabUpdates" },
];

const sortOptions: { key: AppSortKey; labelKey: string }[] = [
  { key: "name", labelKey: "apps.sortName" },
  { key: "size", labelKey: "apps.sortSize" },
  { key: "lastUsed", labelKey: "apps.sortLastUsed" },
  { key: "installed", labelKey: "apps.sortInstalled" },
];

const startupScopes: { value: "all" | StartupScope; labelKey: string }[] = [
  { value: "all", labelKey: "deep.risk.all" },
  { value: "user", labelKey: "startup.scopeUser" },
  { value: "system", labelKey: "startup.scopeSystem" },
];

const updateSourceOptions = computed<{ value: UpdateSourceFilter; labelKey: string }[]>(() => {
  if (settingsStore.info?.os === "windows") {
    return [
      { value: "all", labelKey: "updates.sourceAll" },
      { value: "winget", labelKey: "updates.sourceWinget" },
      { value: "scoop", labelKey: "updates.sourceScoop" },
      { value: "aiCli", labelKey: "updates.sourceAiCli" },
      { value: "manual", labelKey: "updates.sourceManual" },
    ];
  }
  return [
    { value: "all", labelKey: "updates.sourceAll" },
    { value: "homebrew", labelKey: "updates.sourceHomebrew" },
    { value: "mas", labelKey: "updates.sourceMas" },
    { value: "aiCli", labelKey: "updates.sourceAiCli" },
    { value: "manual", labelKey: "updates.sourceManual" },
  ];
});

const showIgnoredModel = computed({
  get: () => updatesStore.showIgnored,
  set: (val: boolean) => {
    updatesStore.showIgnored = val;
  },
});

const showSearchField = computed(
  () => searchExpanded.value || appsStore.searchQuery.length > 0,
);

function onSearchBlur(): void {
  if (!appsStore.searchQuery) {
    searchExpanded.value = false;
  }
}

const includeCliModel = computed({
  get: () => appsStore.includeCli,
  set: (val: boolean) => {
    appsStore.includeCli = val;
    void appsStore.loadApps();
  },
});

const isRefreshing = computed(() =>
  appsStore.activeSubTab === "startup" ? startupStore.loading : appsStore.loading,
);

function selectSubTab(tab: AppsSubTab): void {
  appsStore.activeSubTab = tab;
  if (tab === "startup" && startupStore.entries.length === 0 && !startupStore.loading) {
    void startupStore.loadStartup();
  }
}

function handleRefresh(): void {
  if (appsStore.activeSubTab === "startup") {
    void startupStore.loadStartup();
  } else if (appsStore.activeSubTab === "uninstall") {
    void appsStore.loadApps();
  }
}

function normalizeAppPaths(paths: string[]): string[] {
  return paths.filter((p) => p.replace(/[/\\]+$/, "").toLowerCase().endsWith(".app"));
}

async function handleDroppedPaths(paths: string[]): Promise<void> {
  const appPaths = normalizeAppPaths(paths);
  if (!appPaths.length) return;
  const matched = await appsStore.inspectDropped(appPaths);
  if (matched.length === 1) {
    appsStore.activeSubTab = "uninstall";
    appsStore.openUninstall(matched[0], "full");
  }
}

function onDragEnter(): void {
  dragDepth += 1;
  isDragging.value = true;
}

function onDragOver(event: DragEvent): void {
  event.preventDefault();
  isDragging.value = true;
}

function onDragLeave(): void {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) {
    isDragging.value = false;
  }
}

function onDrop(event: DragEvent): void {
  event.preventDefault();
  dragDepth = 0;
  isDragging.value = false;
  const files = event.dataTransfer?.files;
  if (!files || !files.length) return;
  const paths: string[] = [];
  for (let i = 0; i < files.length; i += 1) {
    const file = files[i] as File & { path?: string };
    if (typeof file.path === "string" && file.path) {
      paths.push(file.path);
    }
  }
  if (paths.length) {
    void handleDroppedPaths(paths);
  }
}

onMounted(async () => {
  if (appsStore.entries.length === 0 && !appsStore.loading) {
    void appsStore.loadApps();
  }
  if (appsStore.activeSubTab === "startup" && startupStore.entries.length === 0 && !startupStore.loading) {
    void startupStore.loadStartup();
  }

  if (!api.inTauri()) return;
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        isDragging.value = true;
      } else if (payload.type === "leave") {
        dragDepth = 0;
        isDragging.value = false;
      } else if (payload.type === "drop") {
        dragDepth = 0;
        isDragging.value = false;
        void handleDroppedPaths(payload.paths);
      }
    });
    if (disposed) {
      unlisten();
    } else {
      unlistenDrop = unlisten;
    }
  } catch {
    // Gracefully ignore if drag-drop listener is unavailable (e.g. non-Tauri preview).
  }
});

onUnmounted(() => {
  disposed = true;
  if (unlistenDrop) {
    try {
      unlistenDrop();
    } catch {
      // Ignore cleanup errors on teardown.
    }
    unlistenDrop = null;
  }
});
</script>

<template>
  <main
    class="apps-shell"
    :class="{ 'drop-active': isDragging }"
    @dragenter.prevent="onDragEnter"
    @dragover.prevent="onDragOver"
    @dragleave="onDragLeave"
    @drop.prevent="onDrop"
  >
    <div class="apps-subbar">
      <div class="apps-subbar-left">
        <div class="seg seg-pill sub-pill apps-subtabs" role="tablist">
          <button
            v-for="tab in subTabs"
            :key="tab.id"
            type="button"
            role="tab"
            :aria-selected="appsStore.activeSubTab === tab.id"
            class="seg-btn"
            :class="{ active: appsStore.activeSubTab === tab.id }"
            @click="selectSubTab(tab.id)"
          >
            {{ t(tab.labelKey) }}
          </button>
        </div>

        <button
          v-if="appsStore.activeSubTab !== 'updates'"
          type="button"
          class="btn btn-icon-plain apps-refresh-icon"
          :disabled="isRefreshing"
          :title="t('apps.refresh')"
          :aria-label="t('apps.refresh')"
          @click="handleRefresh"
        >
          <Icon :name="isRefreshing ? 'spinner' : 'refresh'" :size="14" :class="{ spin: isRefreshing }" />
        </button>
      </div>

      <div class="apps-controls">
        <template v-if="appsStore.activeSubTab === 'uninstall'">
          <label class="apps-cli-toggle">
            <Toggle
              v-model="includeCliModel"
              :disabled="appsStore.loading"
              :label="t('apps.includeCli')"
            />
            <span>{{ t("apps.includeCli") }}</span>
          </label>

          <div class="apps-sort-text" role="group">
            <button
              v-for="opt in sortOptions"
              :key="opt.key"
              type="button"
              class="apps-text-tab"
              :class="{ active: appsStore.sortKey === opt.key }"
              @click="appsStore.setSort(opt.key)"
            >
              <span>{{ t(opt.labelKey) }}</span>
              <span
                v-if="appsStore.sortKey === opt.key"
                class="mono-num sort-arrow"
                aria-hidden="true"
              >
                {{ appsStore.sortAsc ? "↑" : "↓" }}
              </span>
            </button>
          </div>

          <div v-if="showSearchField" class="search-wrap search-pill-wrap apps-search-pill">
            <span class="search-icon"><Icon name="search" :size="13" /></span>
            <input
              v-model="appsStore.searchQuery"
              type="search"
              class="text-input search-pill-input"
              :placeholder="t('apps.searchPlaceholder')"
              @blur="onSearchBlur"
            />
          </div>
          <button
            v-else
            type="button"
            class="btn btn-icon-plain apps-search-trigger"
            :title="t('apps.searchPlaceholder')"
            :aria-label="t('apps.searchPlaceholder')"
            @click="searchExpanded = true"
          >
            <Icon name="search" :size="14" />
          </button>
        </template>

        <div
          v-else-if="appsStore.activeSubTab === 'startup'"
          class="apps-sort-text"
          role="group"
        >
          <button
            v-for="scope in startupScopes"
            :key="scope.value"
            type="button"
            class="apps-text-tab"
            :class="{ active: startupStore.scopeFilter === scope.value }"
            @click="startupStore.scopeFilter = scope.value"
          >
            {{ t(scope.labelKey) }}
          </button>
        </div>

        <template v-else-if="appsStore.activeSubTab === 'updates'">
          <span v-if="!updatesStore.isAuthorized" class="updates-offline-pill">
            <span class="updates-dot" aria-hidden="true" />
            <span>{{ t("updates.networkOffPill") }}</span>
          </span>
          <template v-else>
            <div class="apps-sort-text" role="group">
              <button
                v-for="src in updateSourceOptions"
                :key="src.value"
                type="button"
                class="apps-text-tab"
                :class="{ active: updatesStore.sourceFilter === src.value }"
                @click="updatesStore.sourceFilter = src.value"
              >
                {{ t(src.labelKey) }}
              </button>
            </div>

            <label class="apps-cli-toggle">
              <Toggle
                v-model="showIgnoredModel"
                :label="t('updates.showIgnored')"
              />
              <span>{{ t("updates.showIgnored") }}</span>
            </label>

            <button
              type="button"
              class="btn btn-sm"
              :disabled="updatesStore.checking || updatesStore.running"
              @click="updatesStore.checkUpdates()"
            >
              <Icon
                :name="updatesStore.checking ? 'spinner' : 'refresh'"
                :size="13"
                :class="{ spin: updatesStore.checking }"
              />
              <span>{{ updatesStore.checking ? t("updates.checkingBtn") : t("updates.checkBtn") }}</span>
            </button>

            <button
              type="button"
              class="btn btn-sm btn-primary"
              :disabled="updatesStore.checking || updatesStore.running || updatesStore.updatableCount === 0"
              @click="updatesStore.runAll()"
            >
              <span>{{ t("updates.updateAllBtn") }}</span>
            </button>
          </template>
        </template>
      </div>
    </div>

    <div class="apps-stage">
      <AppListView v-if="appsStore.activeSubTab === 'uninstall'" />
      <StartupListView v-else-if="appsStore.activeSubTab === 'startup'" />
      <UpdatesView v-else />
    </div>

    <div v-if="isDragging" class="apps-drop-overlay" aria-hidden="true">
      <div class="glass-panel apps-drop-banner">
        <Icon name="package" :size="24" />
        <span>{{ t("apps.dropHint") }}</span>
      </div>
    </div>

    <UninstallModal />
    <BatchUninstallModal />
  </main>
</template>
