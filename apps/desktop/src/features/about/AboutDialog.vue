<script setup lang="ts">
import DialogSheet from "../../components/DialogSheet.vue";
import BrandMark from "../../components/BrandMark.vue";
import Icon from "../../components/Icon.vue";
import { useSettingsStore } from "../../stores/settings";
import { useDoctorStore } from "../../stores/doctor";
import * as api from "../../lib/api";
import { t } from "../../i18n";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const settingsStore = useSettingsStore();
const doctorStore = useDoctorStore();

function openDoctorReport(): void {
  emit("close");
  void doctorStore.generate();
}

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
    <template #header-extra>
      <span class="mono-num" style="font-size: 11.5px; color: var(--text-secondary)">
        v{{ settingsStore.info?.version ?? "0.1.0" }} (Local)
      </span>
    </template>

    <div style="display: flex; align-items: center; gap: 14px; padding: 2px 0">
      <BrandMark :size="56" />
      <div style="min-width: 0">
        <div style="font-size: 14px; font-weight: 600; color: var(--text-primary)">
          {{ t("about.tagline") }}
        </div>
        <div style="font-size: 12px; color: var(--text-secondary); margin-top: 3px">
          {{ t("about.taglineSub") }}
        </div>
      </div>
    </div>

    <div class="group-card" style="padding: 12px 14px">
      <div style="font-size: 11.5px; color: var(--text-secondary); margin-bottom: 6px">
        {{ t("about.protectedReadonly") }}
      </div>
      <div
        v-if="settingsStore.info?.protectedSummary.length"
        class="mono"
        style="font-size: 11.5px; color: var(--text-primary); line-height: 1.6"
      >
        {{ settingsStore.info.protectedSummary.join(" · ") }}
      </div>
      <div
        v-else
        class="mono"
        style="font-size: 11.5px; color: var(--text-primary)"
      >
        /System · /Library/Apple · C:\Windows\System32
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn" @click="openDoctorReport">
        <Icon name="stethoscope" :size="14" />
        <span>{{ t("status.doctorBtn") }}</span>
      </button>
      <button type="button" class="btn" @click="openTrashFolder">
        <Icon name="trash" :size="14" />
        <span>{{ t("about.openTrash") }}</span>
      </button>
      <button type="button" class="btn btn-secondary-glass" @click="emit('close')">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
