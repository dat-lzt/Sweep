<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import type { UpdateEntry, UpdateItemStatus, UpdateSource } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import { useSettingsStore } from "../../stores/settings";
import { useSweepStore } from "../../stores/sweep";
import { useUpdatesStore } from "../../stores/updates";
import * as api from "../../lib/api";
import { formatError } from "../../lib/errors";
import { formatDateTime } from "../../lib/format";
import { t } from "../../i18n";

const updatesStore = useUpdatesStore();
const settingsStore = useSettingsStore();
const sweep = useSweepStore();

const isWindows = computed(() => settingsStore.info?.os === "windows");

const platformSourcesLabel = computed(() =>
  isWindows.value ? "WinGet · Scoop · npm" : "Homebrew · App Store · npm",
);

const lastCheckedText = computed(() =>
  updatesStore.checkedAtMs
    ? t("updates.lastChecked", { time: formatDateTime(updatesStore.checkedAtMs) })
    : t("updates.notCheckedYet"),
);

const queuePercent = computed(() => {
  if (updatesStore.total <= 0) return 0;
  return Math.min(100, Math.round((updatesStore.completed / updatesStore.total) * 100));
});

const selfUpdateFooterText = computed(() => {
  if (updatesStore.selfUpdate.enabled && updatesStore.selfUpdate.reasonKey) {
    return t("updates.selfUpdateFooterUnconfigured");
  }
  return t("updates.selfUpdateFooterOff");
});

function sourceLabel(source: UpdateSource): string {
  switch (source) {
    case "homebrew":
      return t("updates.sourceHomebrew");
    case "mas":
      return t("updates.sourceMas");
    case "winget":
      return t("updates.sourceWinget");
    case "scoop":
      return t("updates.sourceScoop");
    case "aiCli":
      return t("updates.sourceAiCli");
    case "sparkle":
      return t("updates.sourceSparkle");
    case "direct":
      return t("updates.sourceDirect");
  }
}

function statusLabel(status: UpdateItemStatus): string {
  switch (status) {
    case "available":
      return t("updates.statusAvailable");
    case "upToDate":
      return t("updates.statusUpToDate");
    case "queued":
      return t("updates.statusQueued");
    case "updating":
      return t("updates.statusUpdating");
    case "waitingForExit":
      return t("updates.statusWaitingForExit");
    case "updated":
      return t("updates.statusUpdated");
    case "ignored":
      return t("updates.statusIgnored");
    case "manualOnly":
      return t("updates.statusManualOnly");
    case "failed":
      return t("updates.statusFailed");
    case "cancelled":
      return t("updates.statusCancelled");
  }
}

function statusBadgeClass(status: UpdateItemStatus): string {
  if (status === "updating" || status === "queued") return "badge-accent";
  if (status === "updated") return "badge-success";
  if (status === "waitingForExit") return "badge-caution";
  if (status === "failed") return "badge-danger";
  return "";
}

async function revealEntry(entry: UpdateEntry): Promise<void> {
  if (!entry.installPath) return;
  try {
    await api.revealPath(entry.installPath);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

async function onIgnore(entry: UpdateEntry): Promise<void> {
  try {
    await updatesStore.ignoreItem(entry.id, entry.latestVersion || null);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

async function onUnignore(entry: UpdateEntry): Promise<void> {
  try {
    await updatesStore.unignoreItem(entry.id);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

onMounted(() => {
  void updatesStore.initListeners();
  if (
    updatesStore.isAuthorized &&
    updatesStore.checkedAtMs === null &&
    !updatesStore.checking
  ) {
    void updatesStore.checkUpdates(false);
  }
});

onUnmounted(() => {
  updatesStore.disposeListeners();
});
</script>

<template>
  <!-- W12b · Default Offline Consent Gate -->
  <div v-if="!updatesStore.isAuthorized" class="updates-shell">
    <div class="updates-gate-stage">
      <section class="updates-gate-card" aria-labelledby="updates-gate-title">
        <div class="updates-gate-icon" aria-hidden="true">
          <Icon name="shield" :size="26" />
        </div>

        <h1 id="updates-gate-title" class="updates-gate-title">
          {{ t("updates.gateTitle") }}
        </h1>
        <p class="updates-gate-desc">
          {{ t("updates.gateDesc") }}
        </p>

        <div class="updates-gate-meta">
          <div class="updates-gate-row">
            <span class="updates-gate-label">{{ t("updates.gateSourcesLabel") }}</span>
            <span class="mono-num updates-gate-val">{{ platformSourcesLabel }}</span>
          </div>
          <div class="updates-gate-row">
            <span class="updates-gate-label">{{ t("updates.gateSelfUpdateLabel") }}</span>
            <span class="updates-gate-val accent">{{ t("updates.gateDefaultOff") }}</span>
          </div>
        </div>

        <div class="updates-gate-actions">
          <button
            type="button"
            class="btn btn-primary btn-lg"
            :disabled="updatesStore.checking"
            @click="updatesStore.enableNetworkAndCheck()"
          >
            {{ t("updates.gateEnableBtn") }}
          </button>
          <button
            type="button"
            class="btn btn-lg"
            :disabled="updatesStore.checking"
            @click="updatesStore.checkOnce()"
          >
            {{ t("updates.gateOnceBtn") }}
          </button>
        </div>

        <p v-if="updatesStore.error" class="updates-error-note" role="alert">
          {{ updatesStore.error }}
        </p>
      </section>
    </div>

    <footer class="glass-footer updates-footer">
      <span class="updates-footer-left">
        <span class="updates-dot" aria-hidden="true" />
        <span>{{ t("updates.offlineFooter") }}</span>
      </span>
      <span class="updates-footer-right">{{ selfUpdateFooterText }}</span>
    </footer>
  </div>

  <!-- W12 · Software Updates Workbench -->
  <div v-else class="updates-shell">
    <div class="apps-content updates-content">
      <div class="apps-summary-bar">
        <div class="apps-summary-left">
          <span class="apps-summary-count mono-num">
            {{
              t("updates.summary", {
                actionable: updatesStore.actionableCount,
                auto: updatesStore.updatableCount,
              })
            }}
          </span>
          <span class="apps-drop-hint mono-num">{{ lastCheckedText }}</span>
        </div>
        <span class="apps-drop-hint mono-num">
          {{
            t("updates.statsIgnoredWaiting", {
              ignored: updatesStore.ignoredCount,
              waiting: updatesStore.waitingCount,
            })
          }}
        </span>
      </div>

      <div v-if="updatesStore.error" class="updates-error-strip" role="alert">
        <Icon name="warn" :size="13" />
        <span>{{ updatesStore.error }}</span>
      </div>

      <div
        v-if="updatesStore.sourceErrors.length > 0"
        class="updates-source-errors"
        role="status"
      >
        <span
          v-for="(err, idx) in updatesStore.sourceErrors"
          :key="`${err.source}-${idx}`"
          class="badge badge-caution"
          :title="err.detail ?? undefined"
        >
          {{ sourceLabel(err.source) }} · {{ t(err.reasonKey) }}
        </span>
      </div>

      <div class="apps-list-card">
        <div
          v-if="updatesStore.checking && updatesStore.entries.length === 0"
          class="apps-loading-state"
        >
          <Icon name="spinner" :size="18" class="spin" />
          <span>{{ t("updates.checkingBtn") }}</span>
        </div>

        <EmptyState
          v-else-if="updatesStore.entries.length === 0"
          :title="t('updates.emptyTitle')"
          :description="t('updates.emptyDesc')"
          icon="refresh"
        >
          <button
            type="button"
            class="btn btn-primary"
            style="margin-top: 6px"
            :disabled="updatesStore.checking"
            @click="updatesStore.checkUpdates()"
          >
            <Icon name="refresh" :size="14" />
            <span>{{ t("updates.checkBtn") }}</span>
          </button>
        </EmptyState>

        <EmptyState
          v-else-if="updatesStore.filteredEntries.length === 0"
          :title="t('updates.noMatchTitle')"
          :description="t('updates.noMatchDesc')"
          icon="shield"
        />

        <div v-else class="w4-list-scroll" role="list">
          <div
            v-for="entry in updatesStore.filteredEntries"
            :key="entry.id"
            role="listitem"
            class="w4-card-row updates-row"
            :class="{
              selected: entry.status === 'updating' || entry.status === 'queued',
              ignored: entry.status === 'ignored',
            }"
          >
            <div class="app-row-icon updates-row-icon" aria-hidden="true">
              <Icon
                :name="entry.source === 'aiCli' ? 'terminal' : 'package'"
                :size="18"
              />
            </div>

            <div class="w4-row-main">
              <div class="w4-row-title-line">
                <span class="item-title truncate">{{ entry.name }}</span>
                <span class="badge updates-source-badge">
                  {{ sourceLabel(entry.source) }}
                </span>
                <span class="badge" :class="statusBadgeClass(entry.status)">
                  {{ statusLabel(entry.status) }}
                </span>
              </div>
              <div class="item-path-row">
                <span class="mono-num updates-version-diff">
                  <template v-if="entry.latestVersion">
                    {{ entry.currentVersion || "—" }} → {{ entry.latestVersion }}
                  </template>
                  <template v-else>
                    {{ entry.currentVersion || "—" }}
                  </template>
                </span>
                <span
                  v-if="entry.reasonKey"
                  class="updates-reason-text truncate"
                  :title="entry.detail ?? undefined"
                >
                  · {{ t(entry.reasonKey) }}
                </span>
              </div>
            </div>

            <div class="w4-row-tail updates-row-actions">
              <template v-if="entry.status === 'ignored'">
                <button
                  type="button"
                  class="row-text-btn"
                  @click="onUnignore(entry)"
                >
                  {{ t("updates.restoreBtn") }}
                </button>
              </template>
              <template v-else-if="entry.status === 'updating' || entry.status === 'queued'">
                <Icon name="spinner" :size="14" class="spin" />
              </template>
              <template v-else-if="entry.canAutoUpdate && entry.status === 'available'">
                <button
                  type="button"
                  class="btn btn-sm btn-primary"
                  :disabled="updatesStore.running"
                  @click="updatesStore.runItems([entry.id])"
                >
                  {{ t("updates.updateBtn") }}
                </button>
                <button
                  type="button"
                  class="row-text-btn"
                  @click="onIgnore(entry)"
                >
                  {{ t("updates.ignoreBtn") }}
                </button>
              </template>
              <template v-else-if="entry.status === 'failed'">
                <button
                  type="button"
                  class="btn btn-sm"
                  :disabled="updatesStore.running"
                  @click="updatesStore.runItems([entry.id])"
                >
                  {{ t("updates.updateBtn") }}
                </button>
                <button
                  type="button"
                  class="row-text-btn"
                  @click="onIgnore(entry)"
                >
                  {{ t("updates.ignoreBtn") }}
                </button>
              </template>
              <template v-else>
                <button
                  v-if="entry.installPath"
                  type="button"
                  class="btn btn-sm"
                  @click="revealEntry(entry)"
                >
                  {{ t("updates.locateBtn") }}
                </button>
                <button
                  v-if="entry.status !== 'updated' && entry.status !== 'upToDate'"
                  type="button"
                  class="row-text-btn"
                  @click="onIgnore(entry)"
                >
                  {{ t("updates.ignoreBtn") }}
                </button>
              </template>
            </div>
          </div>
        </div>
      </div>
    </div>

    <footer class="glass-footer updates-footer">
      <div class="updates-footer-left">
        <span
          class="updates-dot"
          :class="{ active: updatesStore.running }"
          aria-hidden="true"
        />
        <span class="mono-num">
          {{ t("updates.queueLabel", { active: updatesStore.activeConcurrency }) }}
        </span>
        <template v-if="updatesStore.running">
          <div class="updates-footer-bar">
            <ProgressBar :percent="queuePercent" />
          </div>
          <span class="mono-num updates-footer-meta">
            {{
              t("updates.queueProgress", {
                done: updatesStore.completed,
                total: updatesStore.total,
              })
            }}
          </span>
          <button
            type="button"
            class="btn btn-sm"
            @click="updatesStore.cancelRun()"
          >
            {{ t("updates.cancelBtn") }}
          </button>
        </template>
      </div>
      <span class="updates-footer-right">{{ selfUpdateFooterText }}</span>
    </footer>
  </div>
</template>
