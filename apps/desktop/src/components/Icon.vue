<script setup lang="ts">
export type IconName =
  | "spark"
  | "trash"
  | "history"
  | "settings"
  | "info"
  | "close"
  | "folder"
  | "shield"
  | "search"
  | "export"
  | "refresh"
  | "check"
  | "warn"
  | "spinner"
  | "plus"
  | "x"
  | "layers"
  | "terminal"
  | "uninstall"
  | "archive"
  | "copy"
  | "hygiene"
  | "ai"
  | "chevronDown"
  | "sun"
  | "moon"
  | "monitor"
  | "eye"
  | "ban"
  | "arrowRight"
  | "sliders"
  | "clock"
  | "package"
  | "chart"
  | "gauge"
  | "bolt"
  | "sort"
  | "chevronRight"
  | "chevronLeft"
  | "externalLink"
  | "stethoscope"
  | "activity"
  | "cpu"
  | "battery"
  | "wifi"
  | "fan"
  | "lock"
  | "hardDrive";

defineProps<{
  name: IconName;
  size?: number;
}>();
</script>

<template>
  <svg
    :width="size ?? 15"
    :height="size ?? 15"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.6"
    stroke-linecap="round"
    stroke-linejoin="round"
    :class="{ spin: name === 'spinner' }"
    aria-hidden="true"
  >
    <!-- Bespoke 1.6px optical thin-stroke icons matching Stitch W1–W5 -->
    <template v-if="name === 'history'">
      <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
      <path d="M3 3v5h5" />
      <path d="M12 7v5l3 2" />
    </template>
    <template v-else-if="name === 'settings'">
      <path d="M4 7h10" />
      <path d="M18 7h2" />
      <circle cx="16" cy="7" r="2" />
      <path d="M4 17h4" />
      <path d="M12 17h8" />
      <circle cx="10" cy="17" r="2" />
    </template>
    <template v-else-if="name === 'info'">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5" />
      <circle cx="12" cy="8" r="0.6" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'sliders'">
      <path d="M4 6h4M12 6h8M4 12h10M18 12h2M4 18h6M14 18h6" />
      <circle cx="10" cy="6" r="2" />
      <circle cx="16" cy="12" r="2" />
      <circle cx="12" cy="18" r="2" />
    </template>

    <!-- Bespoke 8 Deep Clean sidebar module icons (1.6px uniform weight) -->
    <template v-else-if="name === 'spark'">
      <path d="M14 3l-5 8M5 11h8l-1 4c-.3 1.2-.8 2.4-1.6 3.5L8 21H3l1.4-4.5C4.7 15.4 5 14 5 12.6V11Z" />
      <path d="M17.5 4.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7.7-1.8Z" />
    </template>
    <template v-else-if="name === 'trash'">
      <path d="M3 6h18" />
      <path d="M8 6V4h8v2" />
      <path d="M19 6l-1 14H6L5 6" />
    </template>
    <template v-else-if="name === 'terminal'">
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <path d="m7.5 9.5 3 2.5-3 2.5" />
      <path d="M13 15h3.5" />
    </template>
    <template v-else-if="name === 'uninstall'">
      <path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z" />
      <path d="M4 7.5 12 12l8-4.5" />
      <path d="M12 12v9" />
      <path d="M3 21 21 3" stroke-opacity="0.7" />
    </template>
    <template v-else-if="name === 'archive'">
      <rect x="3" y="4" width="18" height="4.5" rx="1.5" />
      <path d="M5 8.5V19a1.5 1.5 0 0 0 1.5 1.5h11A1.5 1.5 0 0 0 19 19V8.5" />
      <path d="M10 13h4" />
    </template>
    <template v-else-if="name === 'copy'">
      <rect x="9" y="9" width="11" height="11" rx="2.5" />
      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
    </template>
    <template v-else-if="name === 'hygiene'">
      <path d="M12 3l7 3v6c0 5-3.5 8.5-7 9-3.5-.5-7-4-7-9V6l7-3Z" />
      <path d="M9.5 12h5" />
      <path d="M12 9.5v5" />
    </template>
    <template v-else-if="name === 'ai'">
      <path d="M11.5 5c.9 4.6 2.9 6.6 7.5 7.5-4.6.9-6.6 2.9-7.5 7.5-.9-4.6-2.9-6.6-7.5-7.5 4.6-.9 6.6-2.9 7.5-7.5Z" />
      <circle cx="19" cy="5.5" r="1.4" />
    </template>
    <path v-else-if="name === 'chevronDown'" d="m6 9 6 6 6-6" />

    <!-- Utility icons -->
    <path v-else-if="name === 'close' || name === 'x'" d="M18 6 6 18M6 6l12 12" />
    <path v-else-if="name === 'folder'" d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
    <template v-else-if="name === 'shield'">
      <path d="M12 3l7 3v6c0 5-3.5 8.5-7 9-3.5-.5-7-4-7-9V6l7-3Z" />
      <path d="m9.5 12 1.8 1.8 3.7-3.8" />
    </template>
    <template v-else-if="name === 'search'">
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </template>
    <template v-else-if="name === 'export'">
      <path d="M12 3v12" />
      <path d="m7 8 5-5 5 5" />
      <path d="M5 17v2a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-2" />
    </template>
    <template v-else-if="name === 'refresh'">
      <path d="M21 12a9 9 0 1 1-2.64-6.36" />
      <path d="M21 3v6h-6" />
    </template>
    <path v-else-if="name === 'check'" d="M5 13l4 4L19 7" />
    <template v-else-if="name === 'warn'">
      <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z" />
      <line x1="12" y1="9" x2="12" y2="13" />
      <circle cx="12" cy="17" r="0.6" fill="currentColor" stroke="none" />
    </template>
    <path v-else-if="name === 'spinner'" d="M21 12a9 9 0 1 1-6.219-8.56" />
    <path v-else-if="name === 'plus'" d="M12 5v14M5 12h14" />
    <template v-else-if="name === 'layers'">
      <path d="m12 3 9 5-9 5-9-5 9-5Z" />
      <path d="m3 12 9 5 9-5" />
      <path d="m3 16 9 5 9-5" />
    </template>
    <template v-else-if="name === 'sun'">
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
    </template>
    <path v-else-if="name === 'moon'" d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" />
    <template v-else-if="name === 'monitor'">
      <rect x="2" y="4" width="20" height="13" rx="2" />
      <path d="M8 21h8M12 17v4" />
    </template>
    <template v-else-if="name === 'eye'">
      <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
      <circle cx="12" cy="12" r="3" />
    </template>
    <template v-else-if="name === 'ban'">
      <circle cx="12" cy="12" r="9" />
      <path d="m5.7 5.7 12.6 12.6" />
    </template>
    <template v-else-if="name === 'arrowRight'">
      <path d="M5 12h14" />
      <path d="m13 6 6 6-6 6" />
    </template>
    <template v-else-if="name === 'clock'">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 7v5l3 2" />
    </template>
    <template v-else-if="name === 'package'">
      <path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z" />
      <path d="M4 7.5 12 12l8-4.5" />
      <path d="M12 12v9" />
    </template>
    <template v-else-if="name === 'chart'">
      <rect x="3" y="3" width="18" height="18" rx="3" />
      <path d="M3 12h10" />
      <path d="M13 3v18" />
      <path d="M13 14h8" />
    </template>
    <template v-else-if="name === 'gauge'">
      <path d="M5.5 18a9 9 0 1 1 13 0" />
      <path d="M12 14l4-4" />
      <circle cx="12" cy="14" r="1.2" fill="currentColor" stroke="none" />
    </template>
    <path v-else-if="name === 'bolt'" d="M13 2 4 14h7l-1 8 10-12h-7l0-8Z" />
    <template v-else-if="name === 'sort'">
      <path d="m8 9 4-4 4 4" />
      <path d="m8 15 4 4 4-4" />
    </template>
    <path v-else-if="name === 'chevronRight'" d="m9 6 6 6-6 6" />
    <path v-else-if="name === 'chevronLeft'" d="m15 6-6 6 6 6" />
    <template v-else-if="name === 'externalLink'">
      <path d="M14 4h6v6" />
      <path d="M10 14 20 4" />
      <path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" />
    </template>
    <template v-else-if="name === 'stethoscope'">
      <path d="M5 4v5a5 5 0 0 0 10 0V4" />
      <path d="M4 4h2M14 4h2" />
      <path d="M10 14v2a4 4 0 0 0 8 0v-2" />
      <circle cx="18" cy="12" r="2" />
    </template>
    <path v-else-if="name === 'activity'" d="M3 12h4l2.5-6 4 12 2.5-6h5" />
    <template v-else-if="name === 'cpu'">
      <rect x="6" y="6" width="12" height="12" rx="2" />
      <rect x="9.5" y="9.5" width="5" height="5" rx="1" />
      <path d="M9 3v3M15 3v3M9 18v3M15 18v3M3 9h3M3 15h3M18 9h3M18 15h3" />
    </template>
    <template v-else-if="name === 'battery'">
      <rect x="2.5" y="7" width="16.5" height="10" rx="2" />
      <path d="M21.5 10.5v3" />
      <path d="M6.5 10.5v3" />
    </template>
    <template v-else-if="name === 'wifi'">
      <path d="M2.5 9.5a15 15 0 0 1 19 0" />
      <path d="M6 13a10 10 0 0 1 12 0" />
      <path d="M9.5 16.5a5 5 0 0 1 5 0" />
      <circle cx="12" cy="19.5" r="0.8" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'fan'">
      <path d="M12 12c-1-3.5 1-7 4-7s3 3.5-1 5.5" />
      <path d="M12 12c3.5-1 7 1 7 4s-3.5 3-5.5-1" />
      <path d="M12 12c1 3.5-1 7-4 7s-3-3.5 1-5.5" />
      <path d="M12 12c-3.5 1-7-1-7-4s3.5-3 5.5 1" />
      <circle cx="12" cy="12" r="1.4" />
    </template>
    <template v-else-if="name === 'lock'">
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V8a4 4 0 0 1 8 0v3" />
    </template>
    <template v-else-if="name === 'hardDrive'">
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <path d="M3 13h18" />
      <circle cx="7" cy="16" r="0.7" fill="currentColor" stroke="none" />
    </template>
  </svg>
</template>
