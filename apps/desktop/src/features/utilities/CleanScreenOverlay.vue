<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { useUtilitiesStore } from "../../stores/utilities";
import { t } from "../../i18n";

const HOLD_MS = 2000;
const CIRCUMFERENCE = 2 * Math.PI * 22;

const utilities = useUtilitiesStore();
const progress = ref(0);

let holdStart: number | null = null;
let rafId: number | null = null;

const dashOffset = computed(() => CIRCUMFERENCE * (1 - progress.value));

function stopTimer(): void {
  if (rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
  holdStart = null;
  progress.value = 0;
}

function tick(): void {
  if (holdStart === null) return;
  const elapsed = performance.now() - holdStart;
  progress.value = Math.min(1, elapsed / HOLD_MS);
  if (elapsed >= HOLD_MS) {
    stopTimer();
    utilities.stopCleanScreen();
    return;
  }
  rafId = requestAnimationFrame(tick);
}

function onKeyDown(event: KeyboardEvent): void {
  if (!utilities.cleanScreenActive) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape" && holdStart === null) {
    holdStart = performance.now();
    rafId = requestAnimationFrame(tick);
  }
}

function onKeyUp(event: KeyboardEvent): void {
  if (!utilities.cleanScreenActive) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    stopTimer();
  }
}

function blockPointer(event: Event): void {
  if (!utilities.cleanScreenActive) return;
  event.preventDefault();
  event.stopPropagation();
}

watch(
  () => utilities.cleanScreenActive,
  (active) => {
    if (active) {
      window.addEventListener("keydown", onKeyDown, true);
      window.addEventListener("keyup", onKeyUp, true);
      if (document.documentElement.requestFullscreen) {
        document.documentElement.requestFullscreen().catch(() => {
          // Overlay remains full-viewport even if fullscreen is declined.
        });
      }
    } else {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      stopTimer();
      if (document.fullscreenElement && document.exitFullscreen) {
        document.exitFullscreen().catch(() => {});
      }
    }
  },
  { immediate: true },
);

onUnmounted(() => {
  window.removeEventListener("keydown", onKeyDown, true);
  window.removeEventListener("keyup", onKeyUp, true);
  stopTimer();
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="utilities.cleanScreenActive"
      class="clean-screen-overlay"
      role="dialog"
      aria-modal="true"
      :aria-label="t('utilities.cleanScreenTitle')"
      @mousedown="blockPointer"
      @click="blockPointer"
      @contextmenu="blockPointer"
    >
      <div class="clean-screen-pill">
        <svg class="clean-screen-ring" viewBox="0 0 52 52" aria-hidden="true">
          <circle cx="26" cy="26" r="22" class="clean-screen-ring-track" />
          <circle
            cx="26"
            cy="26"
            r="22"
            class="clean-screen-ring-fill"
            :stroke-dasharray="CIRCUMFERENCE"
            :stroke-dashoffset="dashOffset"
          />
        </svg>
        <span class="clean-screen-text">{{ t("utilities.cleanScreenHint") }}</span>
      </div>
    </div>
  </Teleport>
</template>
