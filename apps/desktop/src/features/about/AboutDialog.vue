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
  <DialogSheet :open="open" :title="t('about.title')" max-width="440px" @close="emit('close')">
    <div style="display: flex; align-items: center; gap: 12px">
      <img :src="markUrl" alt="Sweep" style="width: 44px; height: 44px; border-radius: 10px" />
      <div>
        <div style="font-size: 16px; font-weight: 600">Sweep</div>
        <div class="mono-num" style="font-size: 12px; color: var(--text-muted)">
          {{ t("about.version") }} {{ settingsStore.info?.version ?? "0.1.0" }} ·
          {{ t("about.platform") }} {{ settingsStore.info?.os ?? "" }} ({{ settingsStore.info?.arch ?? "" }})
        </div>
      </div>
    </div>

    <div class="callout callout-success">
      <Icon name="shield" :size="15" style="flex-shrink: 0; margin-top: 1px" />
      <div>
        <strong>{{ t("about.offlineTitle") }}</strong>
        <div style="margin-top: 2px">{{ t("about.offlineDesc") }}</div>
      </div>
    </div>

    <div v-if="settingsStore.info?.protectedSummary.length" class="rail-section">
      <div class="rail-label">{{ t("about.protectedTitle") }}</div>
      <div
        v-for="line in settingsStore.info.protectedSummary"
        :key="line"
        class="root-chip mono"
        style="font-size: 11px; color: var(--text-secondary)"
      >
        {{ line }}
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn" @click="openTrashFolder">
        <Icon name="trash" :size="14" />
        {{ t("about.openTrash") }}
      </button>
      <button type="button" class="btn btn-primary" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
