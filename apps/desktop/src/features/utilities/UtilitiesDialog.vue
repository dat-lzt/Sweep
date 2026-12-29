<script setup lang="ts">
import { computed, watch } from "vue";
import type { KeepAwakeMode } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import Toggle from "../../components/Toggle.vue";
import { useSweepStore } from "../../stores/sweep";
import { useUtilitiesStore } from "../../stores/utilities";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const utilities = useUtilitiesStore();
const sweep = useSweepStore();

const awakePresets: Array<{ mode: KeepAwakeMode; labelKey: string }> = [
  { mode: "m15", labelKey: "utilities.keepAwakeM15" },
  { mode: "h1", labelKey: "utilities.keepAwakeH1" },
  { mode: "indefinite", labelKey: "utilities.keepAwakeIndefinite" },
];

const awakeToggleModel = computed({
  get: () => utilities.keepAwake.active,
  set: (val: boolean) => {
    void utilities.setKeepAwake(val ? "h1" : "off");
  },
});

const privacyToggleModel = computed({
  get: () => utilities.privacyWatchEnabled,
  set: (val: boolean) => {
    utilities.setPrivacyWatch(val);
  },
});

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) {
      void utilities.refreshAll();
    }
  },
);

function startClean(): void {
  emit("close");
  utilities.startCleanScreen();
}

async function onEject(deviceId: string, name: string): Promise<void> {
  const ok = await utilities.ejectVolume(deviceId);
  if (ok) {
    sweep.showToast(t("utilities.ejectDone", { name }));
  } else if (utilities.error) {
    sweep.showToast(utilities.error);
  }
}
</script>

<template>
  <DialogSheet
    :open="open"
    :title="t('utilities.title')"
    max-width="680px"
    @close="emit('close')"
  >
    <template #header-icon>
      <Icon name="layers" :size="16" style="color: var(--primary); flex-shrink: 0" />
    </template>

    <div class="utilities-grid">
      <!-- 1. Keep Awake -->
      <article class="utility-card">
        <div class="utility-card-head">
          <div class="utility-title-wrap">
            <strong>{{ t("utilities.keepAwakeTitle") }}</strong>
            <span
              class="badge"
              :class="utilities.keepAwake.active ? 'badge-accent' : ''"
            >
              {{
                utilities.keepAwake.active
                  ? t("utilities.keepAwakeActive")
                  : t("utilities.keepAwakeIdle")
              }}
            </span>
          </div>
          <Toggle
            v-model="awakeToggleModel"
            :disabled="!utilities.keepAwake.supported || utilities.keepAwakeLoading"
            :label="t('utilities.keepAwakeTitle')"
          />
        </div>
        <p class="utility-card-desc">
          {{
            utilities.keepAwake.reasonKey
              ? t(utilities.keepAwake.reasonKey)
              : t("utilities.keepAwakeDesc")
          }}
        </p>
        <div class="utility-preset-row">
          <button
            v-for="p in awakePresets"
            :key="p.mode"
            type="button"
            class="utility-preset-btn"
            :class="{ active: utilities.keepAwake.mode === p.mode }"
            :disabled="!utilities.keepAwake.supported || utilities.keepAwakeLoading"
            @click="utilities.setKeepAwake(p.mode)"
          >
            {{ t(p.labelKey) }}
          </button>
        </div>
      </article>

      <!-- 2. Clean Screen -->
      <article class="utility-card">
        <div class="utility-card-head">
          <div class="utility-title-wrap">
            <strong>{{ t("utilities.cleanScreenTitle") }}</strong>
          </div>
          <span class="badge badge-success">{{ t("utilities.cleanScreenTitle") }}</span>
        </div>
        <p class="utility-card-desc">{{ t("utilities.cleanScreenDesc") }}</p>
        <div class="utility-card-foot">
          <button
            type="button"
            class="btn btn-primary btn-sm"
            @click="startClean"
          >
            <Icon name="monitor" :size="13" />
            <span>{{ t("utilities.cleanScreenStart") }}</span>
          </button>
        </div>
      </article>

      <!-- 3. External Volumes -->
      <article class="utility-card">
        <div class="utility-card-head">
          <div class="utility-title-wrap">
            <strong>{{ t("utilities.volumesTitle") }}</strong>
          </div>
          <span class="utility-meta-count mono-num">
            {{ t("utilities.volumesCount", { count: utilities.volumes.length }) }}
          </span>
        </div>

        <div v-if="utilities.volumes.length === 0" class="utility-empty-note">
          {{ t("utilities.volumesEmpty") }}
        </div>
        <div v-else class="utility-volume-list">
          <div
            v-for="vol in utilities.volumes"
            :key="vol.id"
            class="utility-volume-row"
          >
            <div class="utility-volume-meta">
              <span class="utility-volume-name truncate">{{ vol.name }}</span>
              <span class="mono-num utility-volume-sub truncate">
                {{ formatBytes(vol.totalBytes) }}
                <template v-if="vol.mountPoint"> · {{ vol.mountPoint }}</template>
              </span>
            </div>
            <button
              type="button"
              class="btn btn-sm"
              :disabled="utilities.ejectingDeviceId === vol.deviceId"
              @click="onEject(vol.deviceId, vol.name)"
            >
              {{ t("utilities.ejectBtn") }}
            </button>
          </div>
        </div>
      </article>

      <!-- 4. Privacy Watch (Read-Only) -->
      <article class="utility-card">
        <div class="utility-card-head">
          <div class="utility-title-wrap">
            <strong>{{ t("utilities.privacyTitle") }}</strong>
          </div>
          <Toggle
            v-model="privacyToggleModel"
            :label="t('utilities.privacyTitle')"
          />
        </div>
        <p class="utility-card-desc">
          {{
            !utilities.privacy.supported && utilities.privacyWatchEnabled
              ? t(utilities.privacy.reasonKey ?? "utilities.privacyUnsupported")
              : t("utilities.privacyDesc")
          }}
        </p>
        <div class="utility-sensor-row">
          <div class="utility-sensor-pill">
            <span>{{ t("utilities.privacyCamera") }}</span>
            <span
              class="utility-sensor-state"
              :class="{ active: utilities.privacy.cameraActive }"
            >
              {{
                utilities.privacy.supported
                  ? utilities.privacy.cameraActive
                    ? t("utilities.privacyActive")
                    : t("utilities.privacyIdle")
                  : "—"
              }}
            </span>
          </div>
          <div class="utility-sensor-pill">
            <span>{{ t("utilities.privacyMic") }}</span>
            <span
              class="utility-sensor-state"
              :class="{ active: utilities.privacy.microphoneActive }"
            >
              {{
                utilities.privacy.supported
                  ? utilities.privacy.microphoneActive
                    ? t("utilities.privacyActive")
                    : t("utilities.privacyIdle")
                  : "—"
              }}
            </span>
          </div>
        </div>
      </article>
    </div>

    <div class="utility-preview-strip" aria-hidden="true">
      <div class="utility-preview-ring" />
      <span>{{ t("utilities.cleanScreenHint") }}</span>
    </div>
  </DialogSheet>
</template>
