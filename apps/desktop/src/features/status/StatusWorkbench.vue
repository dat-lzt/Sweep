<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import type { DiskMetrics, HealthGrade, MemoryPressure } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import ProcessTable from "./ProcessTable.vue";
import StaleDevModal from "./StaleDevModal.vue";
import { useStatusStore } from "../../stores/status";
import { useDoctorStore } from "../../stores/doctor";
import { formatBytes } from "../../lib/format";
import { t } from "../../i18n";

const statusStore = useStatusStore();
const doctorStore = useDoctorStore();

const snap = computed(() => statusStore.snapshot);

const primaryDisk = computed<DiskMetrics | null>(() => {
  const disks = snap.value?.disks ?? [];
  if (!disks.length) return null;
  return (
    disks.find((d) => d.mount === "/" || d.mount === "C:\\" || d.mount === "c:\\") ?? disks[0]
  );
});

const memPercent = computed(() => {
  const mem = snap.value?.memory;
  if (!mem || mem.totalBytes <= 0) return 0;
  return Math.min(100, Math.max(0, (mem.usedBytes / mem.totalBytes) * 100));
});

const diskPercent = computed(() => {
  const disk = primaryDisk.value;
  if (!disk || disk.totalBytes <= 0) return 0;
  return Math.min(100, Math.max(0, (disk.usedBytes / disk.totalBytes) * 100));
});

const diskFreeBytes = computed(() => {
  const disk = primaryDisk.value;
  if (!disk) return 0;
  return Math.max(0, disk.totalBytes - disk.usedBytes);
});

const hasPeSplit = computed(() => {
  const cpu = snap.value?.cpu;
  return (
    cpu != null &&
    cpu.pCoreCount != null &&
    cpu.pCoreCount > 0 &&
    cpu.coreUsages.length > cpu.pCoreCount
  );
});

function formatUptime(secs: number): string {
  const totalMins = Math.max(0, Math.floor(secs / 60));
  const days = Math.floor(totalMins / 1440);
  const hours = Math.floor((totalMins % 1440) / 60);
  const mins = totalMins % 60;
  if (days > 0) return t("status.uptimeDaysHours", { days, hours });
  if (hours > 0) return t("status.uptimeHoursMins", { hours, mins });
  return t("status.uptimeMins", { mins });
}

function gradeBadgeClass(grade: HealthGrade): string {
  if (grade === "excellent") return "badge-success";
  if (grade === "good") return "badge-accent";
  if (grade === "fair") return "badge-caution";
  return "badge-danger";
}

function gradeLabel(grade: HealthGrade): string {
  if (grade === "excellent") return t("status.gradeExcellent");
  if (grade === "good") return t("status.gradeGood");
  if (grade === "fair") return t("status.gradeFair");
  return t("status.gradeAttention");
}

function pressureBadgeClass(pressure: MemoryPressure): string {
  if (pressure === "critical") return "badge-danger";
  if (pressure === "warn") return "badge-caution";
  return "badge-success";
}

function pressureLabel(pressure: MemoryPressure): string {
  if (pressure === "critical") return t("status.pressureCritical");
  if (pressure === "warn") return t("status.pressureWarn");
  return t("status.pressureNormal");
}

function buildSparklinePoints(
  values: number[],
  width: number,
  height: number,
  maxOverride?: number,
): string {
  if (values.length === 0) return "";
  const pad = 2;
  const usableW = Math.max(1, width - pad * 2);
  const usableH = Math.max(1, height - pad * 2);
  const maxVal = maxOverride ?? Math.max(...values, 1);
  if (values.length === 1) {
    const y = pad + usableH - Math.min(1, Math.max(0, values[0] / maxVal)) * usableH;
    return `${pad.toFixed(1)},${y.toFixed(1)} ${(pad + usableW).toFixed(1)},${y.toFixed(1)}`;
  }
  return values
    .map((v, i) => {
      const x = pad + (i / (values.length - 1)) * usableW;
      const y = pad + usableH - Math.min(1, Math.max(0, v / maxVal)) * usableH;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

const gpuSparkline = computed(() =>
  buildSparklinePoints(statusStore.gpuHistory, 220, 34, 100),
);

const netMaxRate = computed(() =>
  Math.max(...statusStore.rxHistory, ...statusStore.txHistory, 1024),
);

const rxSparkline = computed(() =>
  buildSparklinePoints(statusStore.rxHistory, 220, 36, netMaxRate.value),
);

const txSparkline = computed(() =>
  buildSparklinePoints(statusStore.txHistory, 220, 36, netMaxRate.value),
);

function formatRate(bytesPerSec: number): string {
  return `${formatBytes(bytesPerSec)}/s`;
}

function coreBarClass(index: number): string {
  const pCount = snap.value?.cpu.pCoreCount;
  if (pCount != null && pCount > 0 && index >= pCount) {
    return "e-core";
  }
  return "p-core";
}

function refreshNow(): void {
  void statusStore.refreshSnapshot();
  void statusStore.refreshProcesses();
}

function onVisibilityChange(): void {
  if (document.hidden) {
    statusStore.stopPolling();
  } else {
    statusStore.startPolling();
  }
}

onMounted(() => {
  if (!document.hidden) {
    statusStore.startPolling();
  }
  document.addEventListener("visibilitychange", onVisibilityChange);
});

onUnmounted(() => {
  document.removeEventListener("visibilitychange", onVisibilityChange);
  statusStore.stopPolling();
});
</script>

<template>
  <main class="status-shell">
    <div class="status-header">
      <div class="status-header-meta">
        <span class="status-header-title">{{ t("nav.status") }}</span>
        <span v-if="snap" class="status-header-sub mono-num">
          <template v-if="snap.chipName">{{ snap.chipName }} · </template>{{ t("status.uptimeFormat", { value: formatUptime(snap.uptimeSecs) }) }}
        </span>
      </div>

      <div class="status-header-actions">
        <button
          type="button"
          class="btn btn-sm"
          @click="statusStore.openStaleDev()"
        >
          <Icon name="terminal" :size="13" />
          <span>{{ t("status.staleDevBtn") }}</span>
        </button>
        <button
          type="button"
          class="btn btn-sm"
          :disabled="doctorStore.loading"
          @click="doctorStore.generate()"
        >
          <Icon name="stethoscope" :size="13" />
          <span>{{ t("status.doctorBtn") }}</span>
        </button>
        <button
          type="button"
          class="btn btn-sm btn-icon"
          :title="t('status.refresh')"
          :aria-label="t('status.refresh')"
          @click="refreshNow"
        >
          <Icon name="refresh" :size="13" />
        </button>
      </div>
    </div>

    <div class="status-scroll">
      <section class="status-grid" :aria-label="t('nav.status')">
        <!-- 1. Health Score -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="activity" :size="13" />
              <span>{{ t("status.healthTitle") }}</span>
            </span>
            <span
              v-if="snap"
              class="badge"
              :class="gradeBadgeClass(snap.health.grade)"
            >
              {{ gradeLabel(snap.health.grade) }}
            </span>
          </div>

          <template v-if="snap">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">{{ snap.health.score }}</span>
              <span class="telemetry-unit mono-num">/100</span>
            </div>
            <div class="telemetry-meta mono-num truncate" :title="snap.chipName || undefined">
              <template v-if="snap.chipName">{{ snap.chipName }} · </template>{{ formatUptime(snap.uptimeSecs) }}
            </div>
            <div class="telemetry-foot truncate">
              {{ snap.health.reasonKeys.map((key) => t(key)).join(" · ") }}
            </div>
          </template>
          <div v-else class="telemetry-empty mono-num">—</div>
        </article>

        <!-- 2. CPU -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="cpu" :size="13" />
              <span>{{ t("status.cpuTitle") }}</span>
            </span>
            <span
              v-if="snap?.cpu.tempC != null"
              class="telemetry-pill mono-num"
            >
              {{ snap.cpu.tempC.toFixed(0) }}°C
            </span>
          </div>

          <template v-if="snap">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">{{ snap.cpu.usagePercent.toFixed(1) }}</span>
              <span class="telemetry-unit mono-num">%</span>
            </div>

            <div
              v-if="snap.cpu.coreUsages.length > 0"
              class="cpu-cores-grid"
              :aria-label="t('status.cpuTitle')"
            >
              <div
                v-for="(usage, idx) in snap.cpu.coreUsages"
                :key="idx"
                class="cpu-core-track"
                :title="`#${idx + 1}: ${usage.toFixed(0)}%`"
              >
                <div
                  class="cpu-core-fill"
                  :class="coreBarClass(idx)"
                  :style="{ height: `${Math.min(100, Math.max(4, usage))}%` }"
                />
              </div>
            </div>

            <div class="telemetry-meta-row">
              <span class="telemetry-meta mono-num truncate">
                {{ t("status.loadAvg") }}
                {{ snap.cpu.loadAvg1m.toFixed(2) }} / {{ snap.cpu.loadAvg5m.toFixed(2) }} / {{ snap.cpu.loadAvg15m.toFixed(2) }}
              </span>
              <span v-if="hasPeSplit" class="cpu-legend">
                <span class="cpu-legend-dot p-core" />{{ t("status.coreP") }}
                <span class="cpu-legend-dot e-core" />{{ t("status.coreE") }}
              </span>
            </div>
            <div class="telemetry-foot truncate" :title="snap.cpu.brand">
              {{ snap.cpu.brand }}
            </div>
          </template>
          <div v-else class="telemetry-empty mono-num">—</div>
        </article>

        <!-- 3. GPU -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="layers" :size="13" />
              <span>{{ t("status.gpuTitle") }}</span>
            </span>
            <span
              v-if="snap?.gpu?.tempC != null"
              class="telemetry-pill mono-num"
            >
              {{ snap.gpu.tempC.toFixed(0) }}°C
            </span>
          </div>

          <template v-if="snap?.gpu">
            <div class="telemetry-metric-row">
              <span v-if="snap.gpu.usagePercent != null" class="telemetry-metric mono-num">
                {{ snap.gpu.usagePercent.toFixed(1) }}
              </span>
              <span v-else class="telemetry-metric mono-num muted">—</span>
              <span v-if="snap.gpu.usagePercent != null" class="telemetry-unit mono-num">%</span>
            </div>

            <svg
              v-if="gpuSparkline"
              class="telemetry-sparkline"
              viewBox="0 0 220 34"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <polyline
                :points="gpuSparkline"
                fill="none"
                stroke="var(--primary)"
                stroke-width="1.6"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
            <div v-else class="telemetry-sparkline-empty" />

            <div class="telemetry-foot truncate" :title="snap.gpu.name ?? undefined">
              {{ snap.gpu.name || "—" }}
            </div>
          </template>
          <div v-else class="telemetry-unsupported">
            <span>{{ t("status.unsupported") }}</span>
          </div>
        </article>

        <!-- 4. Memory -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="gauge" :size="13" />
              <span>{{ t("status.memoryTitle") }}</span>
            </span>
            <span
              v-if="snap"
              class="badge"
              :class="pressureBadgeClass(snap.memory.pressure)"
            >
              {{ pressureLabel(snap.memory.pressure) }}
            </span>
          </div>

          <template v-if="snap">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">{{ memPercent.toFixed(0) }}</span>
              <span class="telemetry-unit mono-num">%</span>
            </div>
            <ProgressBar
              :percent="memPercent"
              :danger="snap.memory.pressure === 'critical'"
            />
            <div class="telemetry-meta mono-num">
              {{ formatBytes(snap.memory.usedBytes) }} / {{ formatBytes(snap.memory.totalBytes) }}
            </div>
            <div class="telemetry-foot mono-num">
              {{ t("status.swapLabel") }}:
              {{ formatBytes(snap.memory.swapUsedBytes) }} / {{ formatBytes(snap.memory.swapTotalBytes) }}
            </div>
          </template>
          <div v-else class="telemetry-empty mono-num">—</div>
        </article>

        <!-- 5. Battery -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="battery" :size="13" />
              <span>{{ t("status.batteryTitle") }}</span>
            </span>
            <span
              v-if="snap?.battery"
              class="badge"
              :class="snap.battery.charging ? 'badge-success' : ''"
            >
              {{ snap.battery.charging ? t("status.charging") : t("status.discharging") }}
            </span>
          </div>

          <template v-if="snap?.battery">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">{{ snap.battery.percent.toFixed(0) }}</span>
              <span class="telemetry-unit mono-num">%</span>
              <span
                v-if="snap.battery.powerWatts != null"
                class="telemetry-inline-stat mono-num"
              >
                {{ snap.battery.powerWatts.toFixed(1) }} W
              </span>
            </div>
            <ProgressBar :percent="snap.battery.percent" />
            <div class="telemetry-meta-row mono-num">
              <span v-if="snap.battery.cycleCount != null" class="telemetry-meta">
                {{ t("status.cyclesLabel") }} {{ snap.battery.cycleCount }}
              </span>
              <span v-if="snap.battery.healthPercent != null" class="telemetry-meta">
                {{ t("status.healthLabel") }} {{ snap.battery.healthPercent.toFixed(0) }}%
              </span>
            </div>
          </template>
          <div v-else class="telemetry-unsupported">
            <span>{{ t("status.unsupported") }}</span>
          </div>
        </article>

        <!-- 6. Disk Free Space -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="hardDrive" :size="13" />
              <span>{{ t("status.diskTitle") }}</span>
            </span>
            <span v-if="primaryDisk" class="telemetry-pill mono truncate">
              {{ primaryDisk.mount }}
            </span>
          </div>

          <template v-if="primaryDisk">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">{{ formatBytes(diskFreeBytes) }}</span>
            </div>
            <ProgressBar :percent="diskPercent" :danger="diskPercent >= 90" />
            <div class="telemetry-meta mono-num">
              {{
                t("status.freeOfTotal", {
                  free: formatBytes(diskFreeBytes),
                  total: formatBytes(primaryDisk.totalBytes),
                })
              }}
            </div>
            <div
              v-if="primaryDisk.smartStatus || primaryDisk.tempC != null"
              class="telemetry-foot mono-num truncate"
            >
              <span v-if="primaryDisk.smartStatus">{{ primaryDisk.smartStatus }}</span>
              <span v-if="primaryDisk.smartStatus && primaryDisk.tempC != null"> · </span>
              <span v-if="primaryDisk.tempC != null">{{ primaryDisk.tempC.toFixed(0) }}°C</span>
            </div>
          </template>
          <div v-else class="telemetry-empty mono-num">—</div>
        </article>

        <!-- 7. Network -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="wifi" :size="13" />
              <span>{{ t("status.networkTitle") }}</span>
            </span>
            <span v-if="snap" class="badge">
              {{ snap.network.isWifi ? t("status.wifi") : t("status.ethernet") }}
            </span>
          </div>

          <template v-if="snap">
            <div class="net-rates-row mono-num">
              <span class="net-rate rx">↓ {{ formatRate(snap.network.rxBytesPerSec) }}</span>
              <span class="net-rate tx">↑ {{ formatRate(snap.network.txBytesPerSec) }}</span>
            </div>

            <svg
              class="telemetry-sparkline"
              viewBox="0 0 220 36"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <polyline
                v-if="rxSparkline"
                :points="rxSparkline"
                fill="none"
                stroke="var(--secondary)"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <polyline
                v-if="txSparkline"
                :points="txSparkline"
                fill="none"
                stroke="var(--primary)"
                stroke-width="1.5"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>

            <div class="telemetry-meta-row mono-num">
              <span class="telemetry-meta truncate">{{ snap.network.interfaceName || "—" }}</span>
              <span
                v-if="snap.network.tracked7dBytes != null || snap.network.tracked30dBytes != null"
                class="telemetry-meta"
              >
                <template v-if="snap.network.tracked7dBytes != null">
                  {{ t("status.tracked7d", { size: formatBytes(snap.network.tracked7dBytes) }) }}
                </template>
                <template
                  v-if="snap.network.tracked7dBytes != null && snap.network.tracked30dBytes != null"
                >
                  ·
                </template>
                <template v-if="snap.network.tracked30dBytes != null">
                  {{ t("status.tracked30d", { size: formatBytes(snap.network.tracked30dBytes) }) }}
                </template>
              </span>
            </div>

            <div class="telemetry-helper-pill truncate" :title="t('status.lowLatencyHelper')">
              {{ t("status.lowLatencyHelper") }}
            </div>
          </template>
          <div v-else class="telemetry-empty mono-num">—</div>
        </article>

        <!-- 8. Fans -->
        <article class="glass-panel telemetry-card">
          <div class="telemetry-head">
            <span class="telemetry-label">
              <Icon name="fan" :size="13" />
              <span>{{ t("status.fanTitle") }}</span>
            </span>
            <span v-if="snap?.fans?.percent != null" class="telemetry-pill mono-num">
              {{ snap.fans.percent.toFixed(0) }}%
            </span>
          </div>

          <template v-if="snap?.fans && snap.fans.rpm.length > 0">
            <div class="telemetry-metric-row">
              <span class="telemetry-metric mono-num">
                {{ snap.fans.rpm.map((r) => r.toLocaleString()).join(" / ") }}
              </span>
              <span class="telemetry-unit mono-num">RPM</span>
            </div>
          </template>
          <div v-else class="telemetry-unsupported compact">
            <span>{{ t("status.unsupported") }}</span>
          </div>

          <div class="fan-preview-controls" role="group" :aria-label="t('status.fanHelperHint')">
            <button type="button" class="fan-preview-btn" disabled>
              {{ t("status.fanAuto") }}
            </button>
            <button type="button" class="fan-preview-btn" disabled>
              {{ t("status.fanCool") }}
            </button>
            <button type="button" class="fan-preview-btn" disabled>
              {{ t("status.fanStrong") }}
            </button>
          </div>
          <div class="telemetry-foot truncate" :title="t('status.fanHelperHint')">
            {{ t("status.fanHelperHint") }}
          </div>
        </article>
      </section>

      <ProcessTable />
    </div>

    <StaleDevModal />

    <DialogSheet
      :open="statusStore.killModal.open"
      :title="
        statusStore.killModal.force
          ? t('status.killConfirmForceTitle')
          : t('status.killConfirmTitle')
      "
      max-width="430px"
      danger
      @close="!statusStore.killing && statusStore.cancelKill()"
    >
      <template #header-icon>
        <Icon name="warn" :size="17" style="color: var(--danger)" />
      </template>
      <p class="diskmap-confirm-body">
        {{
          statusStore.killModal.force
            ? t("status.killConfirmForceBody", {
                name: statusStore.killModal.process?.name ?? "",
                pid: statusStore.killModal.process?.pid ?? 0,
              })
            : t("status.killConfirmBody", {
                name: statusStore.killModal.process?.name ?? "",
                pid: statusStore.killModal.process?.pid ?? 0,
              })
        }}
      </p>
      <template #footer>
        <button
          type="button"
          class="btn"
          :disabled="statusStore.killing"
          @click="statusStore.cancelKill()"
        >
          {{ t("app.cancel") }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="statusStore.killing"
          @click="statusStore.confirmKill()"
        >
          <Icon v-if="statusStore.killing" name="spinner" :size="13" />
          <span>
            {{
              statusStore.killModal.force ? t("status.forceKillBtn") : t("status.killBtn")
            }}
          </span>
        </button>
      </template>
    </DialogSheet>
  </main>
</template>
