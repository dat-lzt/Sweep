<script setup lang="ts">
import type { StartupEntry, StartupKind } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import Toggle from "../../components/Toggle.vue";
import { useStartupStore } from "../../stores/startup";
import { useShellStore } from "../../stores/shell";
import { shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const startupStore = useStartupStore();
const shell = useShellStore();

function kindLabel(kind: StartupKind): string {
  switch (kind) {
    case "loginItem":
      return t("startup.kindLoginItem");
    case "launchAgent":
      return t("startup.kindLaunchAgent");
    case "launchDaemon":
      return t("startup.kindLaunchDaemon");
    case "runKey":
      return t("startup.kindRunKey");
    case "startupFolder":
      return t("startup.kindStartupFolder");
    default:
      return t("startup.kindScheduledTask");
  }
}

function readOnlyHint(entry: StartupEntry): string {
  return entry.reasonKey ? t(entry.reasonKey) : t("startup.controlReadOnly");
}
</script>

<template>
  <div class="apps-content">
    <div class="apps-summary-bar">
      <div class="apps-summary-left">
        <span class="apps-summary-count">{{ t("startup.title") }}</span>
        <span class="mono-num app-row-used muted">
          {{ startupStore.filteredEntries.length }}
        </span>
      </div>
      <div class="apps-summary-right">
        <span class="mono-num app-row-used muted">
          {{ t("startup.scopeUser") }} {{ startupStore.userEntries.length }} ·
          {{ t("startup.scopeSystem") }} {{ startupStore.systemEntries.length }}
        </span>
      </div>
    </div>

    <div class="glass-panel apps-list-card">
      <div v-if="startupStore.loading && startupStore.entries.length === 0" class="apps-loading-state">
        <Icon name="spinner" :size="20" />
        <span>{{ t("startup.loading") }}</span>
      </div>

      <EmptyState
        v-else-if="startupStore.filteredEntries.length === 0"
        :title="t('startup.emptyTitle')"
        :description="t('startup.emptyDesc')"
        icon="bolt"
      >
        <button
          type="button"
          class="btn btn-primary"
          style="margin-top: 6px"
          :disabled="startupStore.loading"
          @click="startupStore.loadStartup()"
        >
          <Icon name="refresh" :size="14" />
          <span>{{ t("apps.refresh") }}</span>
        </button>
      </EmptyState>

      <div v-else class="apps-scroll">
        <div
          v-for="entry in startupStore.filteredEntries"
          :key="entry.id"
          class="app-row startup-row"
        >
          <div class="app-row-icon startup-icon-box" :class="{ orphaned: entry.orphaned }">
            <Icon :name="entry.orphaned ? 'warn' : entry.scope === 'system' ? 'shield' : 'bolt'" :size="17" />
          </div>

          <div class="app-row-main">
            <div class="app-row-title-line">
              <span class="app-row-name truncate">{{ entry.name }}</span>
              <span
                v-if="entry.appName && entry.appName !== entry.name"
                class="app-row-version truncate"
              >
                {{ entry.appName }}
              </span>
              <span class="badge app-arch-badge" :class="entry.scope === 'system' ? 'badge-accent' : ''">
                {{ entry.scope === "user" ? t("startup.scopeUser") : t("startup.scopeSystem") }}
              </span>
              <span class="badge app-arch-badge">
                {{ kindLabel(entry.kind) }}
              </span>
              <span v-if="entry.orphaned" class="badge badge-caution app-arch-badge">
                {{ t("startup.orphanBadge") }}
              </span>
            </div>

            <div class="app-row-meta-line">
              <span
                class="mono truncate app-row-path"
                :title="entry.program ? `${entry.path}\n${entry.program}` : entry.path"
              >
                {{ shortenPath(entry.program || entry.path, 72) }}
              </span>
            </div>
            <div
              v-if="entry.control === 'readOnly' && entry.reasonKey"
              class="startup-reason-line truncate"
            >
              {{ t(entry.reasonKey) }}
            </div>
          </div>

          <div class="app-row-actions">
            <template v-if="entry.control === 'controllable' && !entry.orphaned">
              <span class="startup-state-label" :class="{ on: entry.enabled }">
                {{ entry.enabled ? t("startup.enabled") : t("startup.disabled") }}
              </span>
              <Toggle
                :model-value="entry.enabled"
                :label="entry.name"
                @update:model-value="startupStore.toggleEnabled(entry)"
              />
            </template>

            <button
              v-else-if="entry.control === 'controllable' && entry.orphaned"
              type="button"
              class="btn btn-sm btn-danger"
              @click="startupStore.removeOrphan(entry)"
            >
              {{ t("startup.removeOrphan") }}
            </button>

            <button
              v-else-if="entry.control === 'systemManaged'"
              type="button"
              class="link-btn"
              @click="shell.openSettingsPane('loginItems')"
            >
              <Icon name="externalLink" :size="12" />
              <span>{{ t("startup.openSettings") }}</span>
            </button>

            <span
              v-else
              class="badge"
              :title="readOnlyHint(entry)"
            >
              <Icon name="shield" :size="11" />
              <span>{{ t("startup.controlReadOnly") }}</span>
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
