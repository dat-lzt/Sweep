<script setup lang="ts">
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import markUrl from "../../assets/mark.png";
import { useSettingsStore } from "../../stores/settings";
import * as api from "../../lib/api";
import { t } from "../../i18n";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const settingsStore = useSettingsStore();

async function openTrashFolder(): Promise<void> {
  try {
    await api.openTrash();
  } catch {
    // Non-fatal in browser preview
  }
}
</script>

<template>
  <DialogSheet :open="open" :title="t('about.title')" max-width="460px" @close="emit('close')">
    <div style="display: flex; align-items: center; gap: 14px; padding: 4px 0">
      <img
        :src="markUrl"
        alt="Sweep"
        style="width: 52px; height: 52px; border-radius: 14px; box-shadow: var(--shadow-card)"
      />
      <div>
        <div style="font-family: var(--font-display); font-size: 18px; font-weight: 650; letter-spacing: -0.02em">
          Sweep
        </div>
        <div class="mono-num" style="font-size: 12px; color: var(--text-muted); margin-top: 2px">
          {{ t("about.version") }} {{ settingsStore.info?.version ?? "0.1.0" }} ·
          {{ settingsStore.info?.os ?? "" }} ({{ settingsStore.info?.arch ?? "" }})
        </div>
      </div>
    </div>

    <div class="callout callout-success">
      <Icon name="shield" :size="16" style="flex-shrink: 0; margin-top: 1px" />
      <div>
        <strong>{{ t("about.offlineTitle") }}</strong>
        <div style="margin-top: 2px">{{ t("about.offlineDesc") }}</div>
      </div>
    </div>

    <div v-if="settingsStore.info?.protectedSummary.length">
      <div class="group-title">{{ t("about.protectedTitle") }}</div>
      <div class="group-card">
        <div
          v-for="line in settingsStore.info.protectedSummary"
          :key="line"
          class="group-row mono"
          style="font-size: 11px; color: var(--text-secondary); padding: 8px 12px"
        >
          {{ line }}
        </div>
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn" @click="openTrashFolder">
        <Icon name="trash" :size="14" />
        <span>{{ t("about.openTrash") }}</span>
      </button>
      <button type="button" class="btn btn-primary" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
