<script setup lang="ts">
import markPng from "../assets/mark.png";

const props = defineProps<{
  size?: number;
  variant?: "badge" | "bare";
}>();
</script>

<template>
  <img
    :src="markPng"
    :width="props.size ?? 24"
    :height="props.size ?? 24"
    :class="['brand-mark-img', { elevated: (props.size ?? 24) >= 36 }]"
    alt=""
    aria-hidden="true"
    draggable="false"
  />
</template>
