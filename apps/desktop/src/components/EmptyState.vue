<script setup lang="ts">
import Icon, { type IconName } from "./Icon.vue";

defineProps<{
  title: string;
  description: string;
  icon?: IconName;
}>();
</script>

<template>
  <div class="empty-state">
    <div class="empty-icon-box">
      <Icon :name="icon ?? 'search'" :size="22" />
    </div>
    <h3>{{ title }}</h3>
    <p v-if="description">{{ description }}</p>
    <slot />
  </div>
</template>
