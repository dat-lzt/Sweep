<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import type { DiskFileKind, DiskNode } from "@sweep/contracts";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import { useDiskMapStore } from "../../stores/diskmap";
import { useSweepStore } from "../../stores/sweep";
import { layoutSquarifiedTreemap, OTHER_RECT_ID, type TreemapRect } from "../../lib/treemap";
import * as api from "../../lib/api";
import { formatError } from "../../lib/errors";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const diskmap = useDiskMapStore();
const sweep = useSweepStore();

const wrapRef = ref<HTMLElement | null>(null);
const bounds = ref({ width: 0, height: 0 });
const hovered = ref<TreemapRect | null>(null);
const pointer = ref({ x: 0, y: 0 });

let observer: ResizeObserver | null = null;

function measure(): void {
  const el = wrapRef.value;
  if (!el) return;
  const rect = el.getBoundingClientRect();
  bounds.value = {
    width: Math.max(0, Math.floor(rect.width)),
    height: Math.max(0, Math.floor(rect.height)),
  };
}

onMounted(() => {
  measure();
  if (typeof ResizeObserver !== "undefined" && wrapRef.value) {
    observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) return;
      bounds.value = {
        width: Math.max(0, Math.floor(entry.contentRect.width)),
        height: Math.max(0, Math.floor(entry.contentRect.height)),
      };
    });
    observer.observe(wrapRef.value);
  }
});

onUnmounted(() => {
  observer?.disconnect();
  observer = null;
});

const children = computed<DiskNode[]>(() => diskmap.currentNode?.children ?? []);

const nodeById = computed(() => {
  const map = new Map<string, DiskNode>();
  for (const child of children.value) {
    map.set(child.id, child);
  }
  return map;
});

const rects = computed<TreemapRect[]>(() => {
  if (bounds.value.width < 10 || bounds.value.height < 10 || children.value.length === 0) {
    return [];
  }
  return layoutSquarifiedTreemap(children.value, bounds.value.width, bounds.value.height, 40);
});

function isSynthetic(rect: TreemapRect): boolean {
  return rect.isOther || rect.id === OTHER_RECT_ID;
}

function tileClass(rect: TreemapRect, index: number): string[] {
  const classes = ["treemap-tile"];
  if (isSynthetic(rect)) {
    classes.push("tile-other-agg");
  } else if (rect.fileKind === "app") {
    classes.push("tile-app");
  } else if (rect.isDir) {
    classes.push("tile-dir");
  } else if (rect.fileKind === "media") {
    classes.push("tile-media");
  } else if (rect.fileKind === "model") {
    classes.push("tile-model");
  } else if (rect.fileKind === "archive" || rect.fileKind === "devBuild") {
    classes.push("tile-slate-cobalt");
  } else {
    classes.push("tile-neutral");
  }
  classes.push(`tile-tone-${index % 4}`);
  if (diskmap.selectedIds.has(rect.id)) {
    classes.push("tile-selected");
  }
  if (hovered.value?.id === rect.id) {
    classes.push("tile-hovered");
  }
  if (isSynthetic(rect) && diskmap.multiSelect) {
    classes.push("tile-muted");
  }
  return classes;
}

function tileLabel(rect: TreemapRect): string {
  return isSynthetic(rect) ? t("diskmap.otherItems", { count: rect.otherCount }) : rect.name;
}

function formatSize(bytes: number, isLowerBound: boolean): string {
  const text = formatBytes(bytes);
  return isLowerBound ? `≥ ${text}` : text;
}

function kindLabel(rect: TreemapRect): string {
  if (isSynthetic(rect)) return t("diskmap.kindOther");
  if (rect.isDir && rect.fileKind !== "app") return t("diskmap.kindDir");
  const map: Record<DiskFileKind, string> = {
    media: "diskmap.kindMedia",
    model: "diskmap.kindModel",
    archive: "diskmap.kindArchive",
    devBuild: "diskmap.kindDevBuild",
    document: "diskmap.kindDocument",
    app: "diskmap.kindApp",
    other: "diskmap.kindOther",
  };
  return t(map[rect.fileKind]);
}

function hoveredItemCount(): number | null {
  if (!hovered.value) return null;
  if (isSynthetic(hovered.value)) return hovered.value.otherCount;
  return nodeById.value.get(hovered.value.id)?.itemCount ?? null;
}

function onTileMove(event: MouseEvent, rect: TreemapRect): void {
  const el = wrapRef.value;
  if (!el) return;
  const box = el.getBoundingClientRect();
  pointer.value = {
    x: event.clientX - box.left,
    y: event.clientY - box.top,
  };
  hovered.value = rect;
}

function onTileFocus(rect: TreemapRect): void {
  pointer.value = {
    x: rect.x + Math.min(rect.w * 0.5, 40),
    y: rect.y + Math.min(rect.h * 0.5, 24),
  };
  hovered.value = rect;
}

function onTileLeave(): void {
  hovered.value = null;
}

async function onTileClick(rect: TreemapRect): Promise<void> {
  if (isSynthetic(rect)) return;
  if (diskmap.multiSelect) {
    diskmap.toggleNodeSelected(rect.id);
    return;
  }
  const node = nodeById.value.get(rect.id);
  if (node?.isDir) {
    diskmap.drillInto(node);
    hovered.value = null;
    return;
  }
  try {
    await api.revealPath(rect.path);
  } catch (err) {
    sweep.showToast(formatError(err));
  }
}

const tooltipStyle = computed(() => {
  const pad = 12;
  const estW = 240;
  const estH = 88;
  const x =
    pointer.value.x + pad + estW > bounds.value.width
      ? Math.max(8, pointer.value.x - estW - pad)
      : pointer.value.x + pad;
  const y =
    pointer.value.y + pad + estH > bounds.value.height
      ? Math.max(8, pointer.value.y - estH - pad)
      : pointer.value.y + pad;
  return {
    transform: `translate3d(${x}px, ${y}px, 0)`,
  };
});
</script>

<template>
  <div ref="wrapRef" class="treemap-wrap" @mouseleave="onTileLeave">
    <EmptyState
      v-if="children.length === 0"
      :title="t('diskmap.emptyDirTitle')"
      :description="t('diskmap.emptyDirDesc')"
      icon="folder"
    />

    <template v-else>
      <div
        v-for="(rect, idx) in rects"
        :key="rect.id"
        class="treemap-slot"
        :style="{
          left: `${rect.x}px`,
          top: `${rect.y}px`,
          width: `${rect.w}px`,
          height: `${rect.h}px`,
        }"
      >
        <button
          type="button"
          :class="tileClass(rect, idx)"
          :aria-label="`${tileLabel(rect)} ${formatSize(rect.sizeBytes, rect.isLowerBound)}`"
          :disabled="isSynthetic(rect) && diskmap.multiSelect"
          @mouseenter="onTileMove($event, rect)"
          @mousemove="onTileMove($event, rect)"
          @mouseleave="onTileLeave"
          @focus="onTileFocus(rect)"
          @blur="onTileLeave"
          @click="onTileClick(rect)"
        >
          <span
            v-if="diskmap.multiSelect && !isSynthetic(rect) && rect.w >= 26 && rect.h >= 24"
            class="tile-check"
            :class="{ checked: diskmap.selectedIds.has(rect.id) }"
            aria-hidden="true"
          >
            <Icon v-if="diskmap.selectedIds.has(rect.id)" name="check" :size="10" />
          </span>

          <span v-if="rect.w >= 54 && rect.h >= 28" class="tile-name truncate">
            {{ tileLabel(rect) }}
          </span>
          <span v-if="rect.w >= 72 && rect.h >= 46" class="tile-size mono-num truncate">
            {{ formatSize(rect.sizeBytes, rect.isLowerBound) }}
          </span>
        </button>
      </div>

      <div v-if="hovered" class="treemap-tooltip" :style="tooltipStyle" role="tooltip">
        <div class="treemap-tooltip-head">
          <strong class="truncate">{{ tileLabel(hovered) }}</strong>
          <span class="badge">{{ kindLabel(hovered) }}</span>
        </div>
        <div v-if="!isSynthetic(hovered)" class="mono truncate treemap-tooltip-path">
          {{ shortenPath(hovered.path, 42) }}
        </div>
        <div class="treemap-tooltip-foot mono-num">
          <span>{{ formatSize(hovered.sizeBytes, hovered.isLowerBound) }}</span>
          <span v-if="hoveredItemCount() !== null">
            {{ t("diskmap.itemsCount", { count: hoveredItemCount()! }) }}
          </span>
        </div>
      </div>
    </template>
  </div>
</template>
