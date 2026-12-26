<script setup lang="ts">
import { computed } from "vue";
import markUrl from "../assets/mark.png";
import Icon from "./Icon.vue";

const props = defineProps<{
  tone?: "accent" | "emerald";
  spinning?: boolean;
  progress?: number | null;
  value?: string;
  sub?: string;
  showLogo?: boolean;
  showCheck?: boolean;
  interactive?: boolean;
  ariaLabel?: string;
}>();

const emit = defineEmits<{ (e: "press"): void }>();

const radius = 108;
const circumference = 2 * Math.PI * radius;

const dashOffset = computed(() => {
  if (props.progress == null) return circumference;
  const clamped = Math.min(1, Math.max(0, props.progress));
  return circumference * (1 - clamped);
});
</script>

<template>
  <div class="orb-stage">
    <div
      class="orb-aurora"
      :class="{ 'is-scanning': spinning, 'is-emerald': tone === 'emerald' }"
    />

    <svg class="orb-ring-svg" viewBox="0 0 248 248" aria-hidden="true">
      <defs>
        <linearGradient id="sweepOrbAccent" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#818cf8" />
          <stop offset="52%" stop-color="#38bdf8" />
          <stop offset="100%" stop-color="#2fd492" />
        </linearGradient>
        <linearGradient id="sweepOrbEmerald" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="#34d399" />
          <stop offset="100%" stop-color="#10b981" />
        </linearGradient>
      </defs>

      <!-- Subtle whisper track -->
      <circle
        cx="124"
        cy="124"
        :r="radius"
        fill="none"
        stroke="var(--gauge-track)"
        stroke-width="2"
      />

      <!-- Animated liquid progress arc -->
      <circle
        v-if="spinning || (progress != null && progress > 0)"
        cx="124"
        cy="124"
        :r="radius"
        fill="none"
        :stroke="tone === 'emerald' ? 'url(#sweepOrbEmerald)' : 'url(#sweepOrbAccent)'"
        stroke-width="4"
        stroke-linecap="round"
        :stroke-dasharray="circumference"
        :stroke-dashoffset="spinning ? circumference * 0.72 : dashOffset"
        :class="{ 'orb-ring-sweep': spinning }"
        style="transition: stroke-dashoffset 440ms cubic-bezier(0.22, 1, 0.36, 1)"
      />
    </svg>

    <button
      v-if="interactive"
      type="button"
      class="orb-core"
      :aria-label="ariaLabel"
      @click="emit('press')"
    >
      <img v-if="showLogo" :src="markUrl" alt="" class="orb-logo" />
      <div v-else-if="showCheck" class="orb-check">
        <Icon name="check" :size="24" />
      </div>
      <template v-else>
        <span class="orb-value" :class="{ compact: (value?.length ?? 0) > 8 }">{{ value }}</span>
        <span v-if="sub" class="orb-sub">{{ sub }}</span>
      </template>
    </button>

    <div v-else class="orb-core">
      <div v-if="showCheck" class="orb-check">
        <Icon name="check" :size="24" />
      </div>
      <template v-else>
        <span class="orb-value" :class="{ compact: (value?.length ?? 0) > 8 }">{{ value }}</span>
        <span v-if="sub" class="orb-sub">{{ sub }}</span>
      </template>
    </div>
  </div>
</template>
