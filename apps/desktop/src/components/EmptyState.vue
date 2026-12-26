<script setup lang="ts">
import Icon from "./Icon.vue";

defineProps<{
  title: string;
  description: string;
  icon?: "search" | "shield" | "spark" | "folder";
}>();
</script>

<template>
  <div class="empty-state">
    <Icon :name="icon ?? 'search'" :size="28" style="color: var(--text-muted)" />
    <h3>{{ title }}</h3>
    <p>{{ description }}</p>
    <slot />
  </div>
</template>
