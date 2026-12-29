<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  isSweepError,
  type Appearance,
  type DeleteStrategy,
  type KeepStrategy,
  type Language,
  type TrayConfig,
} from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Segmented from "../../components/Segmented.vue";
import Toggle from "../../components/Toggle.vue";
import Icon from "../../components/Icon.vue";
import { useSettingsStore } from "../../stores/settings";
import { useSweepStore } from "../../stores/sweep";
import { formatError } from "../../lib/errors";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const settingsStore = useSettingsStore();
const sweep = useSweepStore();

const whitelistInput = ref("");
const whitelistError = ref<string | null>(null);

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) {
      whitelistError.value = null;
    }
  },
);

const appearanceOptions = computed(() => [
  { value: "dark" as Appearance, label: t("settings.appearanceDark") },
  { value: "light" as Appearance, label: t("settings.appearanceLight") },
  { value: "system" as Appearance, label: t("settings.appearanceSystem") },
]);

const languageOptions = computed(() => [
  { value: "system" as Language, label: t("settings.languageSystem") },
  { value: "zh-CN" as Language, label: "简体中文" },
  { value: "en" as Language, label: "English" },
]);

const strategyOptions = computed(() => [
  { value: "trash" as DeleteStrategy, label: t("history.trash") },
  { value: "permanent" as DeleteStrategy, label: t("history.permanent") },
]);

const keepOptions = computed(() => [
  { value: "oldest" as KeepStrategy, label: t("deep.rail.keepOldest") },
  { value: "newest" as KeepStrategy, label: t("deep.rail.keepNewest") },
  { value: "shallowest" as KeepStrategy, label: t("deep.rail.keepShallowest") },
]);

async function patch(data: Parameters<typeof settingsStore.update>[0]): Promise<void> {
  await settingsStore.update(data);
  sweep.hydrateFromSettings();
  sweep.showToast(t("settings.saved"));
}

async function patchTray(data: Partial<TrayConfig>): Promise<void> {
  const current = settingsStore.settings;
  const trayEnabled = data.trayEnabled ?? current.trayEnabled;
  const next: TrayConfig = {
    trayEnabled,
    trayShowMetrics: data.trayShowMetrics ?? current.trayShowMetrics,
    trayHideDockIcon: trayEnabled
      ? (data.trayHideDockIcon ?? current.trayHideDockIcon)
      : false,
    trafficTrackingEnabled: data.trafficTrackingEnabled ?? current.trafficTrackingEnabled,
  };
  try {
    await settingsStore.applyTrayConfig(next);
    sweep.showToast(t("settings.saved"));
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

async function addDir(key: "devRoots" | "scanRoots" | "customJunkDirs"): Promise<void> {
  const dir = await api.pickDirectory();
  if (!dir) return;
  await patch({ [key]: [...settingsStore.settings[key], dir] });
}

async function removeDir(key: "devRoots" | "scanRoots" | "customJunkDirs", dir: string): Promise<void> {
  await patch({ [key]: settingsStore.settings[key].filter((d) => d !== dir) });
}

function handleWhitelistError(err: unknown): void {
  if (isSweepError(err) && err.code === "SETTINGS_INVALID") {
    whitelistError.value = t("settings.whitelistInvalid");
  } else {
    whitelistError.value = formatError(err);
  }
}

async function addWhiteFromInput(event?: KeyboardEvent): Promise<void> {
  if (event?.isComposing) return;
  const value = whitelistInput.value.trim();
  if (!value) return;
  whitelistError.value = null;
  try {
    await settingsStore.addWhitelistPath(value);
    whitelistInput.value = "";
    sweep.showToast(t("settings.saved"));
  } catch (err) {
    handleWhitelistError(err);
  }
}

async function addWhite(): Promise<void> {
  try {
    const dir = await api.pickDirectory();
    if (!dir) return;
    whitelistError.value = null;
    await settingsStore.addWhitelistPath(dir);
    sweep.showToast(t("settings.saved"));
  } catch (err) {
    handleWhitelistError(err);
  }
}

async function removeWhite(dir: string): Promise<void> {
  await settingsStore.removeWhitelistPath(dir);
}

async function clearIgnoredUpdates(): Promise<void> {
  await patch({ ignoredUpdates: [] });
  sweep.showToast(t("updates.settingsIgnoredCleared"));
}

async function resetAll(): Promise<void> {
  try {
    await settingsStore.reset();
    sweep.hydrateFromSettings();
    sweep.showToast(t("settings.saved"));
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}
</script>

<template>
  <DialogSheet :open="open" :title="t('settings.title')" max-width="620px" @close="emit('close')">
    <template #header-extra>
      <span style="font-size: 11.5px; color: var(--text-secondary)">
        {{ t("settings.localOnlyBadge") }}
      </span>
    </template>

    <!-- General -->
    <div>
      <div class="group-title">{{ t("settings.sectionGeneral") }}</div>
      <div class="group-card">
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.appearance") }}</strong></div>
          <div style="flex-shrink: 0">
            <Segmented
              :model-value="settingsStore.settings.appearance"
              :options="appearanceOptions"
              @update:model-value="(v) => patch({ appearance: v })"
            />
          </div>
        </div>
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.language") }}</strong></div>
          <div style="flex-shrink: 0">
            <Segmented
              :model-value="settingsStore.settings.language"
              :options="languageOptions"
              @update:model-value="(v) => patch({ language: v })"
            />
          </div>
        </div>
      </div>
    </div>

    <!-- Rules -->
    <div>
      <div class="group-title">{{ t("settings.sectionRules") }}</div>
      <div class="group-card">
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.deleteStrategy") }}</strong></div>
          <div style="flex-shrink: 0">
            <Segmented
              :model-value="settingsStore.settings.defaultDeleteStrategy"
              :options="strategyOptions"
              @update:model-value="(v) => patch({ defaultDeleteStrategy: v })"
            />
          </div>
        </div>
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.keepStrategy") }}</strong></div>
          <div style="flex-shrink: 0">
            <Segmented
              :model-value="settingsStore.settings.defaultKeepStrategy"
              :options="keepOptions"
              @update:model-value="(v) => patch({ defaultKeepStrategy: v })"
            />
          </div>
        </div>
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.largeFileMinMb") }}</strong></div>
          <input
            type="number"
            min="1"
            class="num-input"
            style="width: 96px"
            :value="settingsStore.settings.largeFileMinMb"
            @change="(e) => patch({ largeFileMinMb: Number((e.target as HTMLInputElement).value) })"
          />
        </div>
        <div class="group-row">
          <div class="group-meta"><strong>{{ t("settings.oldFileMinDays") }}</strong></div>
          <input
            type="number"
            min="0"
            class="num-input"
            style="width: 96px"
            :value="settingsStore.settings.oldFileMinDays"
            @change="(e) => patch({ oldFileMinDays: Number((e.target as HTMLInputElement).value) })"
          />
        </div>
      </div>
    </div>

    <!-- Directories -->
    <div>
      <div class="group-title">{{ t("settings.sectionDirs") }}</div>
      <div class="group-card">
        <div
          v-for="key in (['devRoots', 'scanRoots', 'customJunkDirs'] as const)"
          :key="key"
          class="group-row"
          style="flex-direction: column; align-items: stretch; gap: 8px"
        >
          <div class="rail-row">
            <div class="group-meta"><strong>{{ t(`settings.${key}`) }}</strong></div>
            <button type="button" class="link-btn" @click="addDir(key)">
              <Icon name="plus" :size="12" />
              <span>{{ t("app.add") }}</span>
            </button>
          </div>
          <div v-if="!settingsStore.settings[key].length" style="font-size: 11.5px; color: var(--text-muted)">
            {{ t("deep.rail.noCustomRoots") }}
          </div>
          <div v-for="dir in settingsStore.settings[key]" :key="dir" class="root-chip">
            <Icon name="folder" :size="12" style="color: var(--text-muted); flex-shrink: 0" />
            <span class="mono truncate" style="flex: 1">{{ dir }}</span>
            <button
              type="button"
              class="link-btn subtle"
              style="padding: 2px"
              :aria-label="t('app.delete')"
              @click="removeDir(key, dir)"
            >
              <Icon name="x" :size="12" />
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Safety -->
    <div>
      <div class="group-title">{{ t("settings.sectionSafety") }}</div>
      <div class="group-card">
        <div class="group-row" style="flex-direction: column; align-items: stretch; gap: 8px">
          <div class="rail-row">
            <div class="group-meta">
              <strong>{{ t("settings.whitelist") }}</strong>
              <span>{{ t("settings.whitelistHint") }}</span>
              <span class="whitelist-wildcard-hint">{{ t("settings.whitelistWildcardHint") }}</span>
            </div>
            <button type="button" class="link-btn" style="flex-shrink: 0" @click="addWhite">
              <Icon name="folder" :size="12" />
              <span>{{ t("app.pickFolder") }}</span>
            </button>
          </div>
          <div class="whitelist-input-row">
            <input
              v-model="whitelistInput"
              type="text"
              class="text-input mono"
              :placeholder="t('settings.whitelistPlaceholder')"
              :aria-label="t('settings.whitelist')"
              :aria-invalid="Boolean(whitelistError)"
              @input="whitelistError = null"
              @keydown.enter.prevent="addWhiteFromInput($event)"
            />
            <button
              type="button"
              class="btn whitelist-add-btn"
              :disabled="!whitelistInput.trim()"
              @click="addWhiteFromInput()"
            >
              <Icon name="plus" :size="12" />
              <span>{{ t("app.add") }}</span>
            </button>
          </div>
          <div v-if="whitelistError" class="whitelist-error" role="alert">
            {{ whitelistError }}
          </div>
          <div v-if="!settingsStore.settings.whitelist.length" style="font-size: 11.5px; color: var(--text-muted)">
            {{ t("settings.whitelistEmpty") }}
          </div>
          <div v-for="dir in settingsStore.settings.whitelist" :key="dir" class="root-chip">
            <Icon name="shield" :size="12" style="color: var(--secondary-text); flex-shrink: 0" />
            <span class="mono truncate" style="flex: 1">{{ dir }}</span>
            <button
              type="button"
              class="link-btn subtle"
              style="padding: 2px"
              :aria-label="t('app.delete')"
              @click="removeWhite(dir)"
            >
              <Icon name="x" :size="12" />
            </button>
          </div>
        </div>

        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("settings.debugLog") }}</strong>
            <span>{{ t("settings.debugLogDesc") }}</span>
          </div>
          <Toggle
            :model-value="settingsStore.settings.debugLog"
            :label="t('settings.debugLog')"
            @update:model-value="(v) => patch({ debugLog: v })"
          />
        </div>
      </div>
    </div>

    <!-- Tray & Traffic -->
    <div>
      <div class="group-title">{{ t("settings.sectionTray") }}</div>
      <div class="group-card">
        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("settings.trayEnabled") }}</strong>
            <span>{{ t("settings.trayEnabledDesc") }}</span>
          </div>
          <Toggle
            :model-value="settingsStore.settings.trayEnabled"
            :label="t('settings.trayEnabled')"
            @update:model-value="(v) => patchTray({ trayEnabled: v })"
          />
        </div>

        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("settings.trayShowMetrics") }}</strong>
          </div>
          <Toggle
            :model-value="settingsStore.settings.trayShowMetrics"
            :disabled="!settingsStore.settings.trayEnabled"
            :label="t('settings.trayShowMetrics')"
            @update:model-value="(v) => patchTray({ trayShowMetrics: v })"
          />
        </div>

        <div v-if="settingsStore.info?.os === 'macos'" class="group-row">
          <div class="group-meta">
            <strong>{{ t("settings.trayHideDockIcon") }}</strong>
          </div>
          <Toggle
            :model-value="settingsStore.settings.trayHideDockIcon"
            :disabled="!settingsStore.settings.trayEnabled"
            :label="t('settings.trayHideDockIcon')"
            @update:model-value="(v) => patchTray({ trayHideDockIcon: v })"
          />
        </div>

        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("settings.trafficTracking") }}</strong>
            <span>{{ t("settings.trafficTrackingDesc") }}</span>
          </div>
          <Toggle
            :model-value="settingsStore.settings.trafficTrackingEnabled"
            :label="t('settings.trafficTracking')"
            @update:model-value="(v) => patchTray({ trafficTrackingEnabled: v })"
          />
        </div>
      </div>
    </div>

    <!-- Software Updates (Optional Network) -->
    <div>
      <div class="group-title">{{ t("updates.settingsSection") }}</div>
      <div class="group-card">
        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("updates.settingsNetworkTitle") }}</strong>
            <span>{{ t("updates.settingsNetworkDesc") }}</span>
          </div>
          <Toggle
            :model-value="settingsStore.settings.updatesNetworkEnabled"
            :label="t('updates.settingsNetworkTitle')"
            @update:model-value="(v) => patch({ updatesNetworkEnabled: v })"
          />
        </div>

        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("updates.settingsSelfUpdateTitle") }}</strong>
            <span>{{ t("updates.settingsSelfUpdateDesc") }}</span>
          </div>
          <Toggle
            :model-value="settingsStore.settings.selfUpdateCheckEnabled"
            :label="t('updates.settingsSelfUpdateTitle')"
            @update:model-value="(v) => patch({ selfUpdateCheckEnabled: v })"
          />
        </div>

        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("updates.settingsClearIgnored", { count: settingsStore.settings.ignoredUpdates.length }) }}</strong>
          </div>
          <button
            type="button"
            class="btn btn-sm"
            :disabled="settingsStore.settings.ignoredUpdates.length === 0"
            @click="clearIgnoredUpdates"
          >
            {{ t("app.reset") }}
          </button>
        </div>
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn" @click="resetAll">
        {{ t("app.reset") }}
      </button>
      <button type="button" class="btn btn-primary" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
