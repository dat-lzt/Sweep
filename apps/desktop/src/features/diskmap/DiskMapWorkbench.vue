<script setup lang="ts">
import { computed } from "vue";
import type { DiskFileKind } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import DiskSidebar from "./DiskSidebar.vue";
import TreemapCanvas from "./TreemapCanvas.vue";
import { useDiskMapStore } from "../../stores/diskmap";
import { useSettingsStore } from "../../stores/settings";
import * as api from "../../lib/api";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const diskmap = useDiskMapStore();
const settingsStore = useSettingsStore();

function defaultScanRoot(): string {
  if (diskmap.rootPath) return diskmap.rootPath;
  if (settingsStore.info?.os === "windows") return "C:\\";
  return "/";
}

function handleStartOrRefresh(): void {
  void diskmap.startScan(defaultScanRoot());
}

async function handlePickFolder(): Promise<void> {
  const picked = await api.pickDirectory();
  if (!picked) return;
  await diskmap.startScan(picked);
}

const showLowerBound = computed(
  () => Boolean(diskmap.currentNode?.isLowerBound || diskmap.isLowerBound),
);

const scanStatusText = computed(() =>
  t("diskmap.calculatingCount", {
    size: formatBytes(diskmap.progress?.estimatedBytes ?? 0),
    count: diskmap.progress?.pendingDirs ?? 0,
  }),
);

function typeLabel(kind: DiskFileKind): string {
  const map: Record<DiskFileKind, string> = {
    media: "diskmap.kindMedia",
    model: "diskmap.kindModel",
    archive: "diskmap.kindArchive",
    devBuild: "diskmap.kindDevBuild",
    document: "diskmap.kindDocument",
    app: "diskmap.kindApp",
    other: "diskmap.kindOther",
  };
  return t(map[kind]);
}

function typeSwatchClass(kind: DiskFileKind): string {
  if (kind === "app") return "swatch-app";
  if (kind === "media") return "swatch-media";
  if (kind === "model") return "swatch-model";
  if (kind === "archive" || kind === "devBuild") return "swatch-slate-cobalt";
  return "swatch-neutral";
}

function onCancelTrash(): void {
  if (diskmap.trashing) return;
  diskmap.cancelTrash();
}
</script>

<template>
  <main class="diskmap-shell">
    <DiskSidebar />

    <section class="diskmap-stage">
      <div class="diskmap-toolbar">
        <div class="diskmap-breadcrumbs" role="navigation" :aria-label="t('diskmap.wholeDisk')">
          <template v-if="diskmap.navStack.length > 0">
            <template v-for="(crumb, idx) in diskmap.navStack" :key="crumb.id">
              <Icon
                v-if="idx > 0"
                name="chevronRight"
                :size="12"
                class="breadcrumb-sep"
              />
              <button
                type="button"
                class="breadcrumb-btn truncate"
                :class="{ current: idx === diskmap.navStack.length - 1 }"
                :title="crumb.path"
                @click="diskmap.jumpToBreadcrumb(idx)"
              >
                {{ idx === 0 && (crumb.path === "/" || /^[A-Za-z]:\\?$/.test(crumb.path)) ? t("diskmap.wholeDisk") : crumb.name }}
              </button>
            </template>
          </template>
          <span v-else class="breadcrumb-btn current">
            {{ t("diskmap.wholeDisk") }}
          </span>
        </div>

        <div class="diskmap-toolbar-actions">
          <button
            type="button"
            class="btn btn-sm"
            :disabled="diskmap.scanning"
            @click="handlePickFolder"
          >
            <Icon name="folder" :size="13" />
            <span>{{ t("diskmap.pickFolder") }}</span>
          </button>

          <button
            v-if="diskmap.rootNode"
            type="button"
            class="btn btn-sm"
            :class="{ 'btn-primary': diskmap.multiSelect }"
            :disabled="diskmap.scanning"
            @click="diskmap.toggleMultiSelect()"
          >
            <Icon :name="diskmap.multiSelect ? 'check' : 'layers'" :size="13" />
            <span>
              {{ diskmap.multiSelect ? t("diskmap.cancelSelect") : t("diskmap.multiSelect") }}
            </span>
          </button>

          <button
            v-if="diskmap.multiSelect && diskmap.selectedCount > 0"
            type="button"
            class="btn btn-sm btn-danger"
            :disabled="diskmap.trashing"
            @click="diskmap.requestTrash()"
          >
            <Icon name="trash" :size="13" />
            <span class="mono-num">
              {{ t("diskmap.moveToTrash") }} ({{ diskmap.selectedCount }} · {{ formatBytes(diskmap.selectedBytes) }})
            </span>
          </button>

          <button
            v-if="diskmap.scanning"
            type="button"
            class="btn btn-icon-plain diskmap-refresh-btn"
            :title="t('diskmap.cancelScan')"
            :aria-label="t('diskmap.cancelScan')"
            @click="diskmap.cancelScan()"
          >
            <Icon name="x" :size="14" />
          </button>
          <button
            v-else
            type="button"
            class="btn"
            :class="diskmap.rootNode ? 'btn-icon-plain diskmap-refresh-btn' : 'btn-sm btn-primary'"
            :title="diskmap.rootNode ? t('diskmap.refresh') : t('diskmap.scanDisk')"
            :aria-label="diskmap.rootNode ? t('diskmap.refresh') : t('diskmap.scanDisk')"
            @click="handleStartOrRefresh"
          >
            <Icon name="refresh" :size="14" />
            <span v-if="!diskmap.rootNode">{{ t("diskmap.scanDisk") }}</span>
          </button>
        </div>
      </div>

      <div v-if="diskmap.scanning" class="diskmap-progress-strip">
        <div class="diskmap-progress-meta">
          <span class="mono-num diskmap-progress-status">{{ scanStatusText }}</span>
          <span v-if="diskmap.progress?.currentPath" class="mono truncate diskmap-progress-path">
            {{ shortenPath(diskmap.progress.currentPath, 58) }}
          </span>
        </div>
        <ProgressBar indeterminate />
      </div>
      <div v-else-if="showLowerBound && diskmap.rootNode" class="diskmap-lowerbound-strip">
        <Icon name="info" :size="12" />
        <span>{{ t("diskmap.lowerBoundHint") }}</span>
      </div>

      <div class="diskmap-canvas-stage">
        <div class="glass-panel diskmap-canvas-card">
          <EmptyState
            v-if="!diskmap.rootNode && !diskmap.scanning"
            :title="t('diskmap.emptyTitle')"
            :description="t('diskmap.emptyDesc')"
            icon="chart"
          >
            <div class="diskmap-empty-actions">
              <button
                type="button"
                class="btn btn-primary"
                @click="handleStartOrRefresh"
              >
                <Icon name="search" :size="14" />
                <span>{{ t("diskmap.scanDisk") }}</span>
              </button>
              <button
                type="button"
                class="btn"
                @click="handlePickFolder"
              >
                <Icon name="folder" :size="14" />
                <span>{{ t("diskmap.pickFolder") }}</span>
              </button>
            </div>
          </EmptyState>

          <div v-else-if="diskmap.scanning && !diskmap.rootNode" class="diskmap-scanning-placeholder">
            <Icon name="spinner" :size="24" />
            <div class="mono-num diskmap-scanning-metric">
              ≥ {{ formatBytes(diskmap.progress?.estimatedBytes ?? 0) }}
            </div>
            <div v-if="diskmap.progress?.currentPath" class="mono truncate diskmap-progress-path">
              {{ shortenPath(diskmap.progress.currentPath, 60) }}
            </div>
          </div>

          <TreemapCanvas v-else />
        </div>
      </div>

      <div
        v-if="diskmap.typeStats.length > 0 && !diskmap.scanning"
        class="diskmap-type-strip"
        :aria-label="t('diskmap.typesTitle')"
      >
        <div
          v-for="stat in diskmap.typeStats"
          :key="stat.kind"
          class="diskmap-type-chip"
        >
          <span class="diskmap-swatch" :class="typeSwatchClass(stat.kind)" />
          <span>{{ typeLabel(stat.kind) }}</span>
          <span class="mono-num diskmap-type-bytes">{{ formatBytes(stat.bytes) }}</span>
        </div>
      </div>
    </section>

    <DialogSheet
      :open="diskmap.confirmTrashOpen"
      :title="t('diskmap.confirmTrashTitle')"
      max-width="440px"
      @close="onCancelTrash"
    >
      <template #header-icon>
        <Icon name="trash" :size="16" style="color: var(--danger); flex-shrink: 0" />
      </template>

      <p class="diskmap-confirm-body">
        {{
          t("diskmap.confirmTrashBody", {
            count: diskmap.selectedCount,
            size: formatBytes(diskmap.selectedBytes),
          })
        }}
      </p>

      <template #footer>
        <button
          type="button"
          class="btn"
          :disabled="diskmap.trashing"
          @click="onCancelTrash"
        >
          {{ t("app.cancel") }}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="diskmap.trashing"
          @click="diskmap.confirmTrash()"
        >
          <Icon v-if="diskmap.trashing" name="spinner" :size="14" />
          <span>{{ t("diskmap.moveToTrash") }}</span>
        </button>
      </template>
    </DialogSheet>
  </main>
</template>
