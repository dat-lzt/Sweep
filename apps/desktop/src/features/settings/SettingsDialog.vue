<script setup lang="ts">
import { computed } from "vue";
import type { Appearance, DeleteStrategy, KeepStrategy, Language } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Segmented from "../../components/Segmented.vue";
import Toggle from "../../components/Toggle.vue";
import Icon from "../../components/Icon.vue";
import { useSettingsStore } from "../../stores/settings";
import { useSweepStore } from "../../stores/sweep";
import * as api from "../../lib/api";
import { t } from "../../i18n";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const settingsStore = useSettingsStore();
const sweep = useSweepStore();

const appearanceOptions = computed(() => [
  { value: "system" as Appearance, label: t("settings.appearanceSystem") },
  { value: "light" as Appearance, label: t("settings.appearanceLight") },
  { value: "dark" as Appearance, label: t("settings.appearanceDark") },
]);

const languageOptions = computed(() => [
  { value: "system" as Language, label: t("settings.languageSystem") },
  { value: "zh-CN" as Language, label: "简体中文" },
  { value: "en" as Language, label: "English" },
]);

const strategyOptions = computed(() => [
  { value: "trash" as DeleteStrategy, label: t("deep.rail.strategyTrash") },
  { value: "permanent" as DeleteStrategy, label: t("deep.rail.strategyPermanent") },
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

async function addDir(key: "devRoots" | "scanRoots" | "customJunkDirs"): Promise<void> {
  const dir = await api.pickDirectory();
  if (!dir) return;
  await patch({ [key]: [...settingsStore.settings[key], dir] });
}

async function removeDir(key: "devRoots" | "scanRoots" | "customJunkDirs", dir: string): Promise<void> {
  await patch({ [key]: settingsStore.settings[key].filter((d) => d !== dir) });
}

async function addWhite(): Promise<void> {
  const dir = await api.pickDirectory();
  if (!dir) return;
  await settingsStore.addWhitelistPath(dir);
  sweep.showToast(t("settings.saved"));
}

async function removeWhite(dir: string): Promise<void> {
  await settingsStore.removeWhitelistPath(dir);
}

async function resetAll(): Promise<void> {
  await settingsStore.reset();
  sweep.hydrateFromSettings();
  sweep.showToast(t("settings.saved"));
}
</script>

<template>
  <DialogSheet :open="open" :title="t('settings.title')" max-width="560px" @close="emit('close')">
    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.appearance") }}</strong>
      </div>
      <div style="width: 220px">
        <Segmented
          :model-value="settingsStore.settings.appearance"
          :options="appearanceOptions"
          @update:model-value="(v) => patch({ appearance: v })"
        />
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.language") }}</strong>
      </div>
      <div style="width: 220px">
        <Segmented
          :model-value="settingsStore.settings.language"
          :options="languageOptions"
          @update:model-value="(v) => patch({ language: v })"
        />
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.deleteStrategy") }}</strong>
      </div>
      <div style="width: 220px">
        <Segmented
          :model-value="settingsStore.settings.defaultDeleteStrategy"
          :options="strategyOptions"
          @update:model-value="(v) => patch({ defaultDeleteStrategy: v })"
        />
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.keepStrategy") }}</strong>
      </div>
      <div style="width: 220px">
        <Segmented
          :model-value="settingsStore.settings.defaultKeepStrategy"
          :options="keepOptions"
          @update:model-value="(v) => patch({ defaultKeepStrategy: v })"
        />
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.largeFileMinMb") }}</strong>
      </div>
      <input
        type="number"
        min="1"
        class="num-input"
        style="width: 100px"
        :value="settingsStore.settings.largeFileMinMb"
        @change="(e) => patch({ largeFileMinMb: Number((e.target as HTMLInputElement).value) })"
      />
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.oldFileMinDays") }}</strong>
      </div>
      <input
        type="number"
        min="0"
        class="num-input"
        style="width: 100px"
        :value="settingsStore.settings.oldFileMinDays"
        @change="(e) => patch({ oldFileMinDays: Number((e.target as HTMLInputElement).value) })"
      />
    </div>

    <div v-for="key in (['devRoots', 'scanRoots', 'customJunkDirs'] as const)" :key="key" class="rail-section">
      <div class="rail-row">
        <strong style="font-size: 12.5px">{{ t(`settings.${key}`) }}</strong>
        <button type="button" class="link-btn" @click="addDir(key)">
          <Icon name="plus" :size="12" /> {{ t("app.add") }}
        </button>
      </div>
      <div v-if="!settingsStore.settings[key].length" style="font-size: 11px; color: var(--text-muted)">
        {{ t("deep.rail.noCustomRoots") }}
      </div>
      <div v-for="dir in settingsStore.settings[key]" :key="dir" class="root-chip">
        <span class="mono truncate">{{ dir }}</span>
        <button type="button" class="link-btn subtle" @click="removeDir(key, dir)">
          <Icon name="x" :size="12" />
        </button>
      </div>
    </div>

    <div class="rail-section">
      <div class="rail-row">
        <div class="setting-meta">
          <strong>{{ t("settings.whitelist") }}</strong>
          <span>{{ t("settings.whitelistHint") }}</span>
        </div>
        <button type="button" class="link-btn" @click="addWhite">
          <Icon name="plus" :size="12" /> {{ t("app.add") }}
        </button>
      </div>
      <div v-if="!settingsStore.settings.whitelist.length" style="font-size: 11px; color: var(--text-muted)">
        {{ t("settings.whitelistEmpty") }}
      </div>
      <div v-for="dir in settingsStore.settings.whitelist" :key="dir" class="root-chip">
        <span class="mono truncate">{{ dir }}</span>
        <button type="button" class="link-btn subtle" @click="removeWhite(dir)">
          <Icon name="x" :size="12" />
        </button>
      </div>
    </div>

    <div class="setting-row">
      <div class="setting-meta">
        <strong>{{ t("settings.debugLog") }}</strong>
        <span>{{ t("settings.debugLogDesc") }}</span>
      </div>
      <Toggle
        :model-value="settingsStore.settings.debugLog"
        :label="t('settings.debugLog')"
        @update:model-value="(v) => patch({ debugLog: v })"
      />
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
