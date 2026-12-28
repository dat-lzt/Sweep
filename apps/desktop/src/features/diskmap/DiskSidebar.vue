<script setup lang="ts">
import { computed } from "vue";
import type { DiskFileKind, DiskNode } from "@sweep/contracts";
import Icon from "../../components/Icon.vue";
import ProgressBar from "../../components/ProgressBar.vue";
import Segmented from "../../components/Segmented.vue";
import { useDiskMapStore, type DiskMapViewMode } from "../../stores/diskmap";
import { useSweepStore } from "../../stores/sweep";
import { OTHER_RECT_ID } from "../../lib/treemap";
import * as api from "../../lib/api";
import { formatError } from "../../lib/errors";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const diskmap = useDiskMapStore();
const sweep = useSweepStore();

const viewOptions = computed<Array<{ value: DiskMapViewMode; label: string }>>(() => [
  { value: "current", label: t("diskmap.currentFolder") },
  { value: "largest", label: t("diskmap.largestFiles") },
]);

const viewModeModel = computed<DiskMapViewMode>({
  get: () => diskmap.viewMode,
  set: (next) => diskmap.setViewMode(next),
});

const sortedChildren = computed<DiskNode[]>(() => {
  const children = diskmap.currentNode?.children ?? [];
  return [...children].sort(
    (a, b) => b.sizeBytes - a.sizeBytes || a.name.localeCompare(b.name),
  );
});

const maxChildBytes = computed(() =>
  sortedChildren.value.reduce((max, n) => Math.max(max, n.sizeBytes), 0),
);

const usagePercent = computed(() => {
  if (diskmap.diskTotalBytes <= 0) return 0;
  return Math.min(100, Math.max(0, (diskmap.diskUsedBytes / diskmap.diskTotalBytes) * 100));
});

const showLowerBound = computed(
  () => Boolean(diskmap.currentNode?.isLowerBound || diskmap.isLowerBound),
);

const summaryBytes = computed(() => {
  if (diskmap.currentNode) return diskmap.currentNode.sizeBytes;
  return diskmap.progress?.estimatedBytes ?? 0;
});

const summaryCount = computed(() => diskmap.currentNode?.itemCount ?? 0);

const positiveGrowthDeltas = computed(() =>
  diskmap.growthDeltas.filter((d) => d.deltaBytes > 0).slice(0, 5),
);

function isOtherNode(node: DiskNode): boolean {
  return node.id === OTHER_RECT_ID;
}

function nodeLabel(node: DiskNode): string {
  if (isOtherNode(node)) {
    return t("diskmap.otherItems", { count: node.itemCount > 0 ? node.itemCount : 1 });
  }
  return node.name;
}

function formatSize(bytes: number, lowerBound = false): string {
  const text = formatBytes(bytes);
  return lowerBound ? `≥ ${text}` : text;
}

function swatchClass(node: DiskNode): string {
  if (isOtherNode(node)) return "swatch-neutral";
  if (node.fileKind === "app") return "swatch-app";
  if (node.isDir) return "swatch-dir";
  if (node.fileKind === "media") return "swatch-media";
  if (node.fileKind === "model") return "swatch-model";
  if (node.fileKind === "archive" || node.fileKind === "devBuild") return "swatch-slate-cobalt";
  return "swatch-neutral";
}

function kindShortLabel(kind: DiskFileKind): string {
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

function barWidth(bytes: number): number {
  if (maxChildBytes.value <= 0 || bytes <= 0) return 0;
  return Math.max(4, (bytes / maxChildBytes.value) * 100);
}

async function onNodeClick(node: DiskNode): Promise<void> {
  if (node.id === OTHER_RECT_ID) return;
  if (diskmap.multiSelect) {
    diskmap.toggleNodeSelected(node.id);
    return;
  }
  if (node.isDir) {
    diskmap.drillInto(node);
    return;
  }
  try {
    await api.revealPath(node.path);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

async function reveal(node: DiskNode): Promise<void> {
  try {
    await api.revealPath(node.path);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}
</script>

<template>
  <aside class="diskmap-sidebar">
    <div class="diskmap-summary-card">
      <div class="diskmap-summary-top">
        <span class="sidebar-summary-label">{{ t("diskmap.diskUsage") }}</span>
        <span class="mono-num diskmap-summary-count">
          {{ t("diskmap.itemsCount", { count: summaryCount }) }}
        </span>
      </div>
      <div class="diskmap-summary-val mono-num">
        {{ formatSize(summaryBytes, showLowerBound) }}
      </div>
      <template v-if="diskmap.diskTotalBytes > 0">
        <ProgressBar :percent="usagePercent" />
        <div class="diskmap-usage-caption mono-num">
          {{
            t("diskmap.usedOfTotal", {
              used: formatBytes(diskmap.diskUsedBytes),
              total: formatBytes(diskmap.diskTotalBytes),
            })
          }}
        </div>
      </template>
    </div>

    <Segmented v-model="viewModeModel" :options="viewOptions" />

    <div class="diskmap-list-scroll">
      <template v-if="diskmap.viewMode === 'current'">
        <div v-if="!sortedChildren.length" class="diskmap-sidebar-empty">
          {{ diskmap.scanning ? t("diskmap.calculating") : t("diskmap.emptyDirTitle") }}
        </div>
        <div
          v-for="child in sortedChildren"
          :key="child.id"
          class="diskmap-item"
          :class="{
            selected: diskmap.selectedIds.has(child.id),
            disabled: isOtherNode(child),
          }"
          role="button"
          :aria-disabled="isOtherNode(child) ? 'true' : undefined"
          :tabindex="isOtherNode(child) ? -1 : 0"
          @click="!isOtherNode(child) && onNodeClick(child)"
          @keydown.enter.prevent="!isOtherNode(child) && onNodeClick(child)"
          @keydown.space.prevent="!isOtherNode(child) && onNodeClick(child)"
        >
          <input
            v-if="diskmap.multiSelect"
            type="checkbox"
            class="check-box"
            :checked="diskmap.selectedIds.has(child.id)"
            :disabled="isOtherNode(child)"
            :aria-label="nodeLabel(child)"
            @click.stop
            @change="diskmap.toggleNodeSelected(child.id)"
          />
          <span v-else class="diskmap-swatch" :class="swatchClass(child)" />

          <div class="diskmap-item-body">
            <div class="diskmap-item-line">
              <span class="diskmap-item-name truncate" :title="nodeLabel(child)">
                <Icon
                  :name="isOtherNode(child) ? 'layers' : child.isDir ? 'folder' : 'archive'"
                  :size="11"
                  class="diskmap-item-icon"
                />
                {{ nodeLabel(child) }}
              </span>
              <span class="mono-num diskmap-item-size">
                {{ formatSize(child.sizeBytes, child.isLowerBound) }}
              </span>
            </div>
            <div class="diskmap-item-bar">
              <div
                class="diskmap-item-bar-fill"
                :class="swatchClass(child)"
                :style="{ width: `${barWidth(child.sizeBytes)}%` }"
              />
            </div>
          </div>
        </div>
      </template>

      <template v-else>
        <div v-if="!diskmap.largestFiles.length" class="diskmap-sidebar-empty">
          {{ diskmap.scanning ? t("diskmap.calculating") : t("diskmap.emptyDirTitle") }}
        </div>
        <div
          v-for="file in diskmap.largestFiles"
          :key="file.id"
          class="diskmap-item diskmap-file-item"
          :class="{ selected: diskmap.selectedIds.has(file.id) }"
          role="button"
          tabindex="0"
          @click="onNodeClick(file)"
          @keydown.enter.prevent="onNodeClick(file)"
          @keydown.space.prevent="onNodeClick(file)"
        >
          <input
            v-if="diskmap.multiSelect"
            type="checkbox"
            class="check-box"
            :checked="diskmap.selectedIds.has(file.id)"
            :aria-label="file.name"
            @click.stop
            @change="diskmap.toggleNodeSelected(file.id)"
          />
          <div class="diskmap-item-body">
            <div class="diskmap-item-line">
              <span class="diskmap-item-name truncate" :title="file.path">{{ file.name }}</span>
              <span class="mono-num diskmap-item-size">{{ formatBytes(file.sizeBytes) }}</span>
            </div>
            <div class="diskmap-file-meta">
              <span class="badge diskmap-kind-badge">{{ kindShortLabel(file.fileKind) }}</span>
              <span class="mono truncate diskmap-file-path" :title="file.path">
                {{ shortenPath(file.path, 26) }}
              </span>
            </div>
          </div>
          <button
            v-if="!diskmap.multiSelect"
            type="button"
            class="btn btn-icon-plain diskmap-reveal-btn"
            :title="t('deep.actions.reveal')"
            :aria-label="t('deep.actions.reveal')"
            @click.stop="reveal(file)"
          >
            <Icon name="eye" :size="12" />
          </button>
        </div>
      </template>
    </div>

    <div v-if="positiveGrowthDeltas.length > 0" class="diskmap-growth-card">
      <div class="diskmap-growth-head">
        <span class="group-title" style="margin: 0">{{ t("diskmap.growthTitle") }}</span>
        <span class="badge badge-caution diskmap-kind-badge">{{ t("diskmap.growthBadge") }}</span>
      </div>
      <div class="diskmap-growth-list">
        <div
          v-for="delta in positiveGrowthDeltas"
          :key="delta.path"
          class="diskmap-growth-row"
          :title="delta.path"
        >
          <span class="truncate">{{ delta.name }}</span>
          <span class="mono-num diskmap-growth-val">
            +{{ formatBytes(delta.deltaBytes) }}
          </span>
        </div>
      </div>
    </div>
  </aside>
</template>
