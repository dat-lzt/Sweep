<script setup lang="ts" generic="T extends string">
export interface SegmentOption<V extends string> {
  value: V;
  label: string;
}

defineProps<{
  modelValue: T;
  options: SegmentOption<T>[];
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: T): void;
}>();
</script>

<template>
  <div class="seg" role="tablist">
    <button
      v-for="opt in options"
      :key="opt.value"
      type="button"
      role="tab"
      :aria-selected="modelValue === opt.value"
      class="seg-btn"
      :class="{ active: modelValue === opt.value }"
      :disabled="disabled"
      @click="emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
