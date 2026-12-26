<script setup lang="ts">
import { computed } from "vue";
import Icon, { type IconName } from "./Icon.vue";

const props = defineProps<{
  tone?: "accent" | "emerald";
  spinning?: boolean;
  progress?: number | null;
  value?: string;
  kicker?: string;
  icon?: IconName;
}>();

const radius = 88;
const circumference = 2 * Math.PI * radius;

const dashOffset = computed(() => {
  if (props.progress == null) return circumference * 0.25;
  const clamped = Math.min(1, Math.max(0, props.progress));
  return circumference * (1 - clamped);
});

const ticks = Array.from({ length: 36 }, (_, i) => {
  const angle = (i * 10 * Math.PI) / 180;
  const inner = i % 3 === 0 ? 73 : 76;
  const outer = 79;
  return {
    x1: 107 + Math.cos(angle) * inner,
    y1: 107 + Math.sin(angle) * inner,
    x2: 107 + Math.cos(angle) * outer,
    y2: 107 + Math.sin(angle) * outer,
    major: i % 3 === 0,
  };
});
</script>

<template>
  <div class="gauge-wrap">
    <div class="gauge-glow" :class="{ 'is-emerald': tone === 'emerald' }" />
    <svg class="gauge-svg" viewBox="0 0 214 214" aria-hidden="true">
      <defs>
        <linearGradient id="sweepGaugeAccent" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="var(--accent-2)" />
          <stop offset="100%" stop-color="var(--accent)" />
        </linearGradient>
        <linearGradient id="sweepGaugeEmerald" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#34d399" />
          <stop offset="100%" stop-color="#0d9668" />
        </linearGradient>
      </defs>

      <!-- Subtle precision tick marks -->
      <line
        v-for="(tk, idx) in ticks"
        :key="idx"
        :x1="tk.x1"
        :y1="tk.y1"
        :x2="tk.x2"
        :y2="tk.y2"
        stroke="var(--gauge-tick)"
        :stroke-width="tk.major ? 1.5 : 1"
        stroke-linecap="round"
        :opacity="tk.major ? 0.9 : 0.45"
      />

      <!-- Outer track ring -->
      <circle
        cx="107"
        cy="107"
        :r="radius"
        fill="none"
        stroke="var(--gauge-track)"
        stroke-width="8"
      />

      <!-- Sweeping or determinate progress arc -->
      <circle
        cx="107"
        cy="107"
        :r="radius"
        fill="none"
        :stroke="tone === 'emerald' ? 'url(#sweepGaugeEmerald)' : 'url(#sweepGaugeAccent)'"
        stroke-width="8"
        stroke-linecap="round"
        :stroke-dasharray="circumference"
        :stroke-dashoffset="spinning ? circumference * 0.72 : dashOffset"
        :class="{ 'gauge-sweep': spinning }"
        style="transition: stroke-dashoffset 420ms cubic-bezier(0.22, 1, 0.36, 1)"
      />
    </svg>

    <div class="gauge-center">
      <div v-if="icon && !value" class="gauge-icon" :class="{ 'is-emerald': tone === 'emerald' }">
        <Icon :name="icon" :size="22" />
      </div>
      <template v-else>
        <span v-if="kicker" class="gauge-kicker">{{ kicker }}</span>
        <span class="gauge-value" :class="{ compact: (value?.length ?? 0) > 8 }">{{ value }}</span>
      </template>
    </div>
  </div>
</template>
