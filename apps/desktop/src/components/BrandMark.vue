<script setup lang="ts">
import { computed } from "vue";

const props = defineProps<{
  size?: number;
  variant?: "badge" | "bare";
}>();

const uid = Math.random().toString(36).slice(2, 8);
const rimId = computed(() => `sw-rim-${uid}`);
const topId = computed(() => `sw-top-${uid}`);
const botId = computed(() => `sw-bot-${uid}`);
</script>

<template>
  <svg
    :width="props.size ?? 20"
    :height="props.size ?? 20"
    viewBox="0 0 120 120"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <defs>
      <linearGradient :id="rimId" x1="12" y1="12" x2="108" y2="108" gradientUnits="userSpaceOnUse">
        <stop offset="0%" stop-color="#7AA2FF" stop-opacity="0.72" />
        <stop offset="100%" stop-color="#3CE3CC" stop-opacity="0.45" />
      </linearGradient>
      <linearGradient :id="topId" x1="24" y1="24" x2="92" y2="60" gradientUnits="userSpaceOnUse">
        <stop offset="0%" :stop-color="props.variant === 'bare' ? 'var(--bm-top-a, #EDF0F7)' : '#EDF0F7'" />
        <stop offset="100%" :stop-color="props.variant === 'bare' ? 'var(--bm-top-b, #7AA2FF)' : '#7AA2FF'" />
      </linearGradient>
      <linearGradient :id="botId" x1="28" y1="60" x2="98" y2="96" gradientUnits="userSpaceOnUse">
        <stop offset="0%" :stop-color="props.variant === 'bare' ? 'var(--bm-bot-a, #3CE3CC)' : '#3CE3CC'" />
        <stop offset="100%" :stop-color="props.variant === 'bare' ? 'var(--bm-bot-b, #0FA896)' : '#0FA896'" />
      </linearGradient>
    </defs>
    <rect
      v-if="props.variant !== 'bare'"
      x="6"
      y="6"
      width="108"
      height="108"
      rx="28"
      fill="#0B0E14"
      :stroke="`url(#${rimId})`"
      stroke-width="3.5"
    />
    <path
      v-if="props.variant === 'bare'"
      d="M38 24H94L78 48H44L30 61H18L38 24Z"
      :fill="`url(#${topId})`"
    />
    <path
      v-else
      d="M40 28H92L78 48H46L34 60H22L40 28Z"
      :fill="`url(#${topId})`"
    />
    <path
      v-if="props.variant === 'bare'"
      d="M90 59H102L82 96H26L42 72H76L90 59Z"
      :fill="`url(#${botId})`"
    />
    <path
      v-else
      d="M86 60H98L80 92H28L42 72H74L86 60Z"
      :fill="`url(#${botId})`"
    />
  </svg>
</template>
