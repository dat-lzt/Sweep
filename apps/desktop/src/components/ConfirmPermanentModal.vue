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
    max-width="430px"
    @close="emit('cancel')"
  >
    <div class="callout callout-danger">
      <Icon name="warn" :size="15" style="flex-shrink: 0; margin-top: 1px" />
      <span>
        {{
          kind === "trash"
            ? t("deep.confirm.trashBody", { count, size: formatBytes(bytes) })
            : t("deep.confirm.permanentBody", { count, size: formatBytes(bytes) })
        }}
      </span>
    </div>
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
