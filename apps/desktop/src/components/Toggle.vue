<script setup lang="ts">
const props = defineProps<{
  modelValue: boolean;
  disabled?: boolean;
  label?: string;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: boolean): void;
}>();

function onChange(event: Event): void {
  const target = event.target as HTMLInputElement;
  const next = target.checked;
  target.checked = props.modelValue;
  emit("update:modelValue", next);
}
</script>

<template>
  <input
    type="checkbox"
    class="switch"
    :checked="modelValue"
    :disabled="disabled"
    :aria-label="label"
    @change="onChange"
  />
</template>
