<script setup lang="ts">
import Icon from "./Icon.vue";
import { t } from "../i18n";

defineProps<{
  open: boolean;
  title: string;
  maxWidth?: string;
}>();

const emit = defineEmits<{
  (e: "close"): void;
}>();
</script>

<template>
  <Transition name="modal-pop">
    <div v-if="open" class="modal-overlay" @click.self="emit('close')">
      <div
        class="modal-sheet"
        role="dialog"
        aria-modal="true"
        :aria-label="title"
        :style="{ maxWidth: maxWidth ?? '540px' }"
      >
        <div class="modal-header">
          <h3>{{ title }}</h3>
          <button
            type="button"
            class="btn btn-ghost btn-icon"
            :aria-label="t('app.close')"
            @click="emit('close')"
          >
            <Icon name="close" :size="16" />
          </button>
        </div>
        <div class="modal-body">
          <slot />
        </div>
        <div v-if="$slots.footer" class="modal-footer">
          <slot name="footer" />
        </div>
      </div>
    </div>
  </Transition>
</template>
