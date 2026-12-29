<script setup lang="ts">
import markPng from "../assets/mark.png";

const props = defineProps<{
  size?: number;
  variant?: "badge" | "bare";
  circle?: boolean;
}>();
</script>

<template>
  <span
    v-if="props.circle"
    class="brand-mark-circle"
    :style="{ width: `${props.size ?? 28}px`, height: `${props.size ?? 28}px` }"
    aria-hidden="true"
  >
    <img :src="markPng" alt="" class="brand-mark-circle-img" draggable="false" />
  </span>
  <img
    v-else
    :src="markPng"
    :width="props.size ?? 24"
    :height="props.size ?? 24"
    :class="['brand-mark-img', { elevated: (props.size ?? 24) >= 36 }]"
    alt=""
    aria-hidden="true"
    draggable="false"
  />
</template>
