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
      <span class="badge badge-accent">
        <span class="badge-dot" aria-hidden="true" />
        <span>{{ t("about.badgeOffline") }}</span>
      </span>
    </template>

    <div class="about-hero">
      <BrandMark :size="68" />
      <h2 class="about-name">{{ t("app.name") }}</h2>
      <div class="about-meta mono-num">
        v{{ settingsStore.info?.version ?? "0.1.0" }}
        <template v-if="settingsStore.info?.os"> · {{ settingsStore.info.os }}</template>
        <template v-if="settingsStore.info?.arch"> · {{ settingsStore.info.arch }}</template>
      </div>
      <p class="about-tagline">{{ t("about.tagline") }} · {{ t("about.taglineSub") }}</p>
    </div>

    <div class="about-spec-card">
      <div class="about-spec-row">
        <span class="about-spec-label">{{ t("about.policyLabel") }}</span>
        <span class="about-spec-val">{{ t("about.policyValue") }}</span>
      </div>
      <div class="about-spec-row">
        <span class="about-spec-label">{{ t("about.protectedTitle") }}</span>
        <span class="about-spec-val mono">
          {{
            settingsStore.info?.protectedSummary.length
              ? settingsStore.info.protectedSummary.join(" · ")
              : "/System · /Library/Apple · C:\\Windows\\System32"
          }}
        </span>
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn about-footer-lead" @click="openDoctorReport">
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
