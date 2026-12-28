<script setup lang="ts">
import type { HealthGrade } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import { useDoctorStore } from "../../stores/doctor";
import { t } from "../../i18n";

const doctorStore = useDoctorStore();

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

function formatUptime(secs: number): string {
  const totalMins = Math.max(0, Math.floor(secs / 60));
  const days = Math.floor(totalMins / 1440);
  const hours = Math.floor((totalMins % 1440) / 60);
  const mins = totalMins % 60;
  if (days > 0) return t("status.uptimeDaysHours", { days, hours });
  if (hours > 0) return t("status.uptimeHoursMins", { hours, mins });
  return t("status.uptimeMins", { mins });
}
</script>

<template>
  <DialogSheet
    :open="doctorStore.open"
    :title="t('doctor.title')"
    max-width="640px"
    @close="doctorStore.close()"
  >
    <template #header-icon>
      <Icon name="stethoscope" :size="16" style="color: var(--primary)" />
    </template>

    <div v-if="doctorStore.loading" class="doctor-loading">
      <Icon name="spinner" :size="18" />
      <span>{{ t("doctor.generating") }}</span>
    </div>

    <template v-else-if="doctorStore.report">
      <div class="group-card doctor-summary-card">
        <div class="doctor-summary-left">
          <div class="doctor-os-line mono">
            {{ doctorStore.report.os }} · {{ doctorStore.report.arch }}
            <template v-if="doctorStore.report.osVersion">
              · {{ doctorStore.report.osVersion }}
            </template>
          </div>
          <div class="doctor-uptime-line mono-num">
            {{ t("status.uptimeFormat", { value: formatUptime(doctorStore.report.uptimeSecs) }) }}
          </div>
        </div>
        <div class="doctor-health-badge">
          <span class="doctor-score mono-num">{{ doctorStore.report.health.score }}/100</span>
          <span class="badge" :class="gradeBadgeClass(doctorStore.report.health.grade)">
            {{ gradeLabel(doctorStore.report.health.grade) }}
          </span>
        </div>
      </div>

      <div class="group-card doctor-checks-card">
        <table class="doctor-checks-table">
          <thead>
            <tr>
              <th>{{ t("doctor.checkItem") }}</th>
              <th>{{ t("doctor.checkStatus") }}</th>
              <th class="right">{{ t("doctor.checkValue") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="check in doctorStore.report.checks" :key="check.key">
              <td>{{ t(check.key) }}</td>
              <td>
                <span
                  class="badge"
                  :class="check.status === 'ok' ? 'badge-success' : 'badge-caution'"
                >
                  {{ check.status === "ok" ? t("doctor.statusOk") : t("doctor.statusWarn") }}
                </span>
              </td>
              <td class="right mono-num">{{ check.value }}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="doctor-logs-section">
        <div class="group-title">{{ t("doctor.logsLabel") }}</div>
        <pre v-if="doctorStore.report.recentLogs.length > 0" class="mono doctor-logs">{{ doctorStore.report.recentLogs.join("\n") }}</pre>
        <div v-else class="doctor-logs-empty">{{ t("doctor.noLogs") }}</div>
      </div>
    </template>

    <template #footer>
      <button
        type="button"
        class="btn"
        :disabled="!doctorStore.report || doctorStore.loading"
        @click="doctorStore.copyMarkdown()"
      >
        <Icon name="copy" :size="14" />
        <span>{{ t("doctor.copyBtn") }}</span>
      </button>
      <button
        type="button"
        class="btn btn-primary"
        :disabled="!doctorStore.report || doctorStore.loading"
        @click="doctorStore.exportMarkdown()"
      >
        <Icon name="export" :size="14" />
        <span>{{ t("doctor.exportBtn") }}</span>
      </button>
      <button type="button" class="btn btn-secondary-glass" @click="doctorStore.close()">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
