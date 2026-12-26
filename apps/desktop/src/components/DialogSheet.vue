<script setup lang="ts">
import Icon from "./Icon.vue";
import { t } from "../i18n";

defineProps<{
  open: boolean;
  title: string;
  maxWidth?: string;
  danger?: boolean;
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
        :class="{ 'modal-danger': danger }"
        :role="danger ? 'alertdialog' : 'dialog'"
        aria-modal="true"
        :aria-label="title"
        :style="{ maxWidth: maxWidth ?? '540px' }"
      >
        <div class="modal-header">
          <div class="modal-header-title">
            <slot name="header-icon" />
            <h3>{{ title }}</h3>
          </div>
          <div style="display: flex; align-items: center; gap: 10px">
            <slot name="header-extra" />
            <button
              type="button"
              class="btn btn-icon-plain"
              :aria-label="t('app.close')"
              @click="emit('close')"
            >
              <Icon name="close" :size="15" />
            </button>
          </div>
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
