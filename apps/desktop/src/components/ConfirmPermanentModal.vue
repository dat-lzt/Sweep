<script setup lang="ts">
import DialogSheet from "./DialogSheet.vue";
import Icon from "./Icon.vue";
import { formatBytes } from "../lib/format";
import { t } from "../i18n";

defineProps<{
  open: boolean;
  kind: "permanent" | "trash";
  count: number;
  bytes: number;
}>();

const emit = defineEmits<{
  (e: "cancel"): void;
  (e: "confirm"): void;
}>();
</script>

<template>
  <DialogSheet
    :open="open"
    :title="kind === 'trash' ? t('deep.confirm.trashTitle') : t('deep.confirm.permanentTitle')"
    max-width="440px"
    danger
    @close="emit('cancel')"
  >
    <template #header-icon>
      <Icon name="warn" :size="17" style="color: var(--danger); flex-shrink: 0" />
    </template>

    <p style="margin: 0; font-size: 13px; line-height: 1.55; color: var(--text-primary)">
      {{
        kind === "trash"
          ? t("deep.confirm.trashBody", { count, size: formatBytes(bytes) })
          : t("deep.confirm.permanentBody", { count, size: formatBytes(bytes) })
      }}
    </p>

    <template #footer>
      <button type="button" class="btn" @click="emit('cancel')">
        {{ t("app.cancel") }}
      </button>
      <button type="button" class="btn btn-danger" @click="emit('confirm')">
        {{ t("deep.confirm.proceed") }}
      </button>
    </template>
  </DialogSheet>
</template>
