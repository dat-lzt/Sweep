<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import type { KeepAwakeMode } from "@sweep/contracts";
import BrandMark from "../../components/BrandMark.vue";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import Toggle from "../../components/Toggle.vue";
import { useStatusStore } from "../../stores/status";
import { useUtilitiesStore } from "../../stores/utilities";
import * as api from "../../lib/api";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const statusStore = useStatusStore();
const utilities = useUtilitiesStore();

const snap = computed(() => statusStore.snapshot);

const memPercent = computed(() => {
  const mem = snap.value?.memory;
  if (!mem || mem.totalBytes <= 0) return 0;
  return Math.min(100, Math.round((mem.usedBytes / mem.totalBytes) * 100));
});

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

function formatRate(bytesPerSec: number): string {
  return `${formatBytes(bytesPerSec)}/s`;
}

async function openMain(): Promise<void> {
  await api.utilitiesToggleTrayPopover("openMain");
}

async function quitApp(): Promise<void> {
  await api.utilitiesToggleTrayPopover("quit");
}

async function startCleanFromTray(): Promise<void> {
  await api.utilitiesToggleTrayPopover("openCleanScreen");
}

async function ejectFirst(): Promise<void> {
  const first = utilities.volumes[0];
  if (!first) return;
  await utilities.ejectVolume(first.deviceId);
}

onMounted(() => {
  statusStore.startPolling();
  void utilities.refreshAll();
});

onUnmounted(() => {
  statusStore.stopPolling();
});
</script>

<template>
  <div class="tray-popover-shell">
    <header class="tray-popover-head">
      <div class="tray-popover-brand">
        <BrandMark :size="24" circle />
        <span class="tray-popover-name">{{ t("app.name") }}</span>
        <span v-if="snap" class="badge badge-success mono-num">
          {{ snap.health.score }}
        </span>
      </div>
      <button
        type="button"
        class="btn btn-icon-plain"
        :title="t('utilities.trayOpenMain')"
        :aria-label="t('utilities.trayOpenMain')"
        @click="openMain"
      >
        <Icon name="externalLink" :size="14" />
      </button>
    </header>

    <section class="tray-metrics-grid">
      <div class="tray-metric-tile">
        <div class="tray-metric-top">
          <span>{{ t("status.cpuTitle") }}</span>
          <span v-if="snap?.cpu.tempC != null" class="mono-num">
            {{ snap.cpu.tempC.toFixed(0) }}°C
          </span>
        </div>
        <div class="tray-metric-val mono-num">
          {{ snap ? `${snap.cpu.usagePercent.toFixed(0)}%` : "—" }}
        </div>
        <ProgressBar :percent="snap?.cpu.usagePercent ?? 0" />
      </div>

      <div class="tray-metric-tile">
        <div class="tray-metric-top">
          <span>{{ t("status.memoryTitle") }}</span>
          <span v-if="snap" class="mono-num">
            {{ formatBytes(snap.memory.usedBytes) }}
          </span>
        </div>
        <div class="tray-metric-val mono-num">
          {{ snap ? `${memPercent}%` : "—" }}
        </div>
        <ProgressBar :percent="memPercent" />
      </div>

      <div class="tray-metric-tile">
        <div class="tray-metric-top">
          <span>{{ t("status.networkTitle") }}</span>
        </div>
        <div class="tray-net-lines mono-num">
          <span class="net-rate rx">↓ {{ formatRate(snap?.network.rxBytesPerSec ?? 0) }}</span>
          <span class="net-rate tx">↑ {{ formatRate(snap?.network.txBytesPerSec ?? 0) }}</span>
        </div>
      </div>

      <div class="tray-metric-tile">
        <div class="tray-metric-top">
          <span>{{ t("status.batteryTitle") }}</span>
          <span v-if="snap?.battery" class="mono-num">
            {{ snap.battery.charging ? t("status.charging") : t("status.discharging") }}
          </span>
        </div>
        <div class="tray-metric-val mono-num">
          {{ snap?.battery ? `${snap.battery.percent.toFixed(0)}%` : "—" }}
        </div>
      </div>
    </section>

    <div class="tray-section-label">{{ t("utilities.title") }}</div>

    <section class="tray-utils-list">
      <div class="tray-util-card">
        <div class="tray-util-row">
          <span class="tray-util-title">
            <Icon name="sun" :size="13" />
            <span>{{ t("utilities.keepAwakeTitle") }}</span>
          </span>
          <Toggle
            v-model="awakeToggleModel"
            :disabled="!utilities.keepAwake.supported"
            :label="t('utilities.keepAwakeTitle')"
          />
        </div>
        <div class="utility-preset-row">
          <button
            v-for="p in awakePresets"
            :key="p.mode"
            type="button"
            class="utility-preset-btn"
            :class="{ active: utilities.keepAwake.mode === p.mode }"
            :disabled="!utilities.keepAwake.supported"
            @click="utilities.setKeepAwake(p.mode)"
          >
            {{ t(p.labelKey) }}
          </button>
        </div>
      </div>

      <div class="tray-util-card tray-util-row">
        <span class="tray-util-title">
          <Icon name="monitor" :size="13" />
          <span>{{ t("utilities.cleanScreenTitle") }}</span>
        </span>
        <button
          type="button"
          class="btn btn-sm"
          @click="startCleanFromTray"
        >
          {{ t("utilities.cleanScreenStart") }}
        </button>
      </div>

      <div class="tray-util-card tray-util-row">
        <span class="tray-util-title">
          <Icon name="hardDrive" :size="13" />
          <span>{{ t("utilities.volumesCount", { count: utilities.volumes.length }) }}</span>
        </span>
        <button
          type="button"
          class="btn btn-sm"
          :disabled="utilities.volumes.length === 0 || utilities.ejectingDeviceId !== null"
          @click="ejectFirst"
        >
          {{ t("utilities.ejectBtn") }}
        </button>
      </div>

      <div class="tray-util-card tray-util-row">
        <span class="tray-util-title">
          <Icon name="shield" :size="13" />
          <span>{{ t("utilities.privacyTitle") }}</span>
        </span>
        <Toggle
          v-model="privacyToggleModel"
          :label="t('utilities.privacyTitle')"
        />
      </div>
    </section>

    <footer class="tray-popover-foot">
      <button type="button" class="link-btn subtle" @click="openMain">
        {{ t("utilities.trayOpenMain") }}
      </button>
      <button type="button" class="link-btn subtle" @click="quitApp">
        {{ t("utilities.trayQuit") }}
      </button>
    </footer>
  </div>
</template>
