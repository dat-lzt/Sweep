<script setup lang="ts">
import Icon, { type IconName } from "./Icon.vue";

defineProps<{
  title: string;
  description: string;
  phase: string;
  icon: IconName;
}>();
</script>

<template>
  <main class="coming-soon-stage">
    <section class="glass-panel coming-soon-card">
      <div class="empty-icon-box coming-soon-icon">
        <Icon :name="icon" :size="22" />
      </div>
      <span class="badge badge-accent">{{ phase }}</span>
      <h2>{{ title }}</h2>
      <p>{{ description }}</p>
      <slot />
    </section>
  </main>
</template>
