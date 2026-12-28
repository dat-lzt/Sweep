<script setup lang="ts">
defineProps<{
  percent?: number | null;
  indeterminate?: boolean;
  danger?: boolean;
}>();
</script>

<template>
  <div class="progress-track" role="progressbar">
    <div
      class="progress-fill"
      :class="{ indeterminate, danger }"
      :style="indeterminate ? undefined : { width: `${Math.min(100, Math.max(0, percent ?? 0))}%` }"
    />
  </div>
</template>
