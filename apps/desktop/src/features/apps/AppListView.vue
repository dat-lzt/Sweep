<script setup lang="ts">
import { ref } from "vue";
import type { AppArch, InstalledAppEntry } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import { useAppsStore } from "../../stores/apps";
import { useSweepStore } from "../../stores/sweep";
import * as api from "../../lib/api";
import { formatError } from "../../lib/errors";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const appsStore = useAppsStore();
const sweep = useSweepStore();
const brokenIcons = ref<Set<string>>(new Set());

function iconSrc(app: InstalledAppEntry): string {
  if (!app.iconPath || !api.inTauri() || brokenIcons.value.has(app.iconPath)) {
    return "";
  }
  return api.fileAssetUrl(app.iconPath);
}

function markBroken(iconPath: string): void {
  const next = new Set(brokenIcons.value);
  next.add(iconPath);
  brokenIcons.value = next;
}

function formatAppSize(app: InstalledAppEntry): string {
  const formatted = formatBytes(app.sizeBytes);
  return app.isLowerBound ? `≥ ${formatted}` : formatted;
}

function archLabel(arch: AppArch): string {
  switch (arch) {
    case "arm64":
      return t("apps.archArm64");
    case "x86_64":
      return t("apps.archX86_64");
    case "universal":
      return t("apps.archUniversal");
    case "x64":
      return t("apps.archX64");
    default:
      return t("apps.archUnknown");
  }
}

function archBadgeClass(arch: AppArch): string {
  if (arch === "arm64") return "badge-accent";
  if (arch === "universal") return "badge-success";
  return "";
}

function formatLastUsed(ms: number | null | undefined): string | null {
  if (ms === null || ms === undefined || ms <= 0) {
    return t("apps.lastUsedNever");
  }
  const diffMs = Math.max(0, Date.now() - ms);
  const days = Math.floor(diffMs / 86_400_000);
  if (days < 1) return t("apps.lastUsedToday");
  if (days < 30) {
    return t("apps.lastUsedAgo", { time: t("apps.unitDays", { n: days }) });
  }
  if (days < 365) {
    const months = Math.max(1, Math.floor(days / 30));
    return t("apps.lastUsedAgo", { time: t("apps.unitMonths", { n: months }) });
  }
  const years = Math.max(1, Math.floor(days / 365));
  return t("apps.lastUsedAgo", { time: t("apps.unitYears", { n: years }) });
}

async function revealApp(app: InstalledAppEntry): Promise<void> {
  try {
    await api.revealPath(app.installPath);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}
</script>

<template>
  <div class="apps-content">
    <div class="apps-summary-bar">
      <div class="apps-summary-left">
        <span class="apps-summary-count mono-num">
          {{ t("apps.installedCount", { count: appsStore.entries.length }) }}
        </span>
        <span class="apps-drop-hint">
          <Icon name="package" :size="12" />
          <span>{{ t("apps.dropHint") }}</span>
        </span>
      </div>
      <div class="apps-summary-right">
        <span class="apps-summary-size mono-num">
          {{ formatBytes(appsStore.totalBytes) }}
        </span>
        <button
          v-if="appsStore.batchSelectedCount > 0"
          type="button"
          class="btn btn-sm btn-primary"
          @click="appsStore.openBatchUninstall()"
        >
          {{ t("apps.batchUninstallBtn", { count: appsStore.batchSelectedCount }) }}
        </button>
      </div>
    </div>

    <div class="glass-panel apps-list-card">
      <div v-if="appsStore.loading && appsStore.entries.length === 0" class="apps-loading-state">
        <Icon name="spinner" :size="20" />
        <span>{{ t("apps.loading") }}</span>
      </div>

      <EmptyState
        v-else-if="appsStore.entries.length === 0"
        :title="t('apps.emptyTitle')"
        :description="t('apps.emptyDesc')"
        icon="package"
      >
        <button
          type="button"
          class="btn btn-primary"
          style="margin-top: 6px"
          :disabled="appsStore.loading"
          @click="appsStore.loadApps()"
        >
          <Icon name="refresh" :size="14" />
          <span>{{ t("apps.refresh") }}</span>
        </button>
      </EmptyState>

      <EmptyState
        v-else-if="appsStore.sortedFilteredEntries.length === 0"
        :title="t('deep.table.noMatchTitle')"
        :description="t('deep.table.noMatchDesc')"
        icon="search"
      />

      <div v-else class="apps-scroll">
        <div
          v-for="app in appsStore.sortedFilteredEntries"
          :key="app.id"
          class="app-row"
          :class="{ 'app-row-selected': appsStore.selectedAppId === app.id }"
          @click="appsStore.selectedAppId = app.id"
        >
          <div class="app-row-icon">
            <img
              v-if="iconSrc(app)"
              :src="iconSrc(app)"
              :alt="app.name"
              class="app-icon-img"
              loading="lazy"
              @error="app.iconPath && markBroken(app.iconPath)"
            />
            <span v-else class="app-icon-fallback">
              <Icon name="package" :size="20" />
            </span>
          </div>

          <div class="app-row-main">
            <div class="app-row-title-line">
              <span class="app-row-name truncate">{{ app.name }}</span>
              <span v-if="app.version" class="app-row-version mono-num">
                v{{ app.version }}
              </span>
              <span class="badge app-arch-badge" :class="archBadgeClass(app.arch)">
                {{ archLabel(app.arch) }}
              </span>
              <span
                v-if="app.protectedReasonKey"
                class="badge badge-caution app-arch-badge"
                :title="t(app.protectedReasonKey)"
              >
                <Icon name="shield" :size="11" />
                <span>{{ t("apps.protectedBadge") }}</span>
              </span>
            </div>

            <div class="app-row-meta-line">
              <span class="mono-num app-row-size">{{ formatAppSize(app) }}</span>
              <span class="meta-sep">·</span>
              <span class="app-row-used" :class="{ muted: !app.lastUsedMs }">
                {{ formatLastUsed(app.lastUsedMs) }}
              </span>
              <span class="meta-sep meta-path-sep">·</span>
              <span class="mono truncate app-row-path" :title="app.installPath">
                {{ shortenPath(app.installPath, 48) }}
              </span>
            </div>
          </div>

          <div class="app-row-actions" @click.stop>
            <button
              type="button"
              class="btn btn-icon-plain"
              :title="t('deep.actions.reveal')"
              :aria-label="t('deep.actions.reveal')"
              @click="revealApp(app)"
            >
              <Icon name="eye" :size="14" />
            </button>
            <span v-if="app.isCli" class="badge badge-accent app-cli-badge">
              {{ t("apps.cliBadge") }}
            </span>
            <template v-else>
              <button
                type="button"
                class="btn btn-sm"
                @click="appsStore.openUninstall(app, 'dataOnly')"
              >
                {{ t("apps.dataOnly") }}
              </button>
              <button
                type="button"
                class="btn btn-sm btn-danger"
                :disabled="Boolean(app.protectedReasonKey)"
                :title="app.protectedReasonKey ? t(app.protectedReasonKey) : undefined"
                @click="appsStore.openUninstall(app, 'full')"
              >
                {{ t("apps.tabUninstall") }}
              </button>
              <input
                type="checkbox"
                class="check-box"
                :checked="appsStore.batchSelectedIds.has(app.id)"
                :disabled="Boolean(app.protectedReasonKey)"
                :aria-label="app.name"
                @change="appsStore.toggleBatchSelect(app.id)"
              />
            </template>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
